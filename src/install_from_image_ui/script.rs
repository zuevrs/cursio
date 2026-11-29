//! The driver of the installer's window for a script (`CURSIO_SCRIPT`), in the builds that draw pictures.
//!
//! The window of the install is not the workspace, so the steps of the workspace's harness do not reach it; these few do. A line is a step, `#` begins a note, and the run ends with the last line
//! or `end` (`quit` too). The installer itself runs as it would for a person (a copy that is made on a thread of its own), so a script that waits for what the window says (`wait_for`) is
//! waiting for the real thing, and a script that wants a state that is too short to be caught, or one that a machine does not get into easily (no room, a copy that is open), puts it
//! on the screen by hand (`show`: the same words that the installer's own events say, made by the same code) and the window then shows nothing of the installer's own until the next
//! button is pressed.
//!
//! - `wait MS`, `wait_for MS TEXT` (the headline and the line, together, contain TEXT; a wait that runs out ends the run with 3),
//! - `show copying PERCENT [home]`, `show installed|same [home]`, `show newer VERSION [home]`, `show running VERSION`, `show noroom NEEDED_BYTES FREE_BYTES`, `show noplace`,
//!   `show failed WORDS`, `show openfailed WORDS`,
//! - `look dark|light`, `click try-again|open-from-image`,
//! - `shot PATH` (a picture of the window), `describe PATH` (what the window says, as text).

use super::{Ask, InstallerView};
use crate::install_from_image::{Already, Event, Stuck};
use crate::theme::{self, Appearance, Theme};
use gpui_kit::{AnyWindowHandle, App, AsyncApp, Entity};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Starts the run of the script at `path` on the window: it ends the program when it ends.
pub(super) fn start(path: PathBuf, window: AnyWindowHandle, view: Entity<InstallerView>, cx: &mut App) {
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("cursio: cannot read {}: {}", path.display(), crate::io_words::why(&error));
            std::process::exit(2);
        }
    };
    cx.spawn(async move |cx| {
        let code = run(&text, window, &view, cx).await;
        if code != 0 {
            std::process::exit(code);
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}

/// The event that the words after `show` stand for.
pub(super) fn event_of(words: &str) -> Option<Event> {
    let mut parts = words.split_whitespace();
    let kind = parts.next()?;
    let rest: Vec<&str> = parts.collect();
    let in_home = rest.contains(&"home");
    let number = |at: usize| rest.get(at).and_then(|word| word.parse::<u64>().ok());
    Some(match kind {
        "copying" => Event::Copying { done: number(0)?, total: 100, in_home },
        "installed" => Event::Opening { already: None, in_home },
        "same" => Event::Opening { already: Some(Already::Same), in_home },
        "newer" => Event::Opening { already: Some(Already::Newer((*rest.first()?).to_string())), in_home },
        "running" => Event::Stuck(Stuck::Running { version: rest.first().map(|word| (*word).to_string()).unwrap_or_default() }),
        "noroom" => Event::Stuck(Stuck::NoRoom { needed: number(0)?, free: number(1)?, in_home }),
        "noplace" => Event::Stuck(Stuck::NoPlace),
        "failed" => Event::Stuck(Stuck::Failed { why: rest.join(" ") }),
        "openfailed" => Event::Stuck(Stuck::OpenFailed { why: rest.join(" ") }),
        _ => return None,
    })
}

async fn sleep(cx: &mut AsyncApp, milliseconds: u64) {
    cx.background_executor().timer(Duration::from_millis(milliseconds)).await;
}

/// Lays out and paints the window now, so that what a step did is what a picture or a question sees.
fn draw(window: &AnyWindowHandle, cx: &mut AsyncApp) {
    let _ = window.update(cx, |_, window, cx| {
        let needed = window.draw(cx);
        needed.clear(cx);
    });
}

async fn shot(window: &AnyWindowHandle, cx: &mut AsyncApp, path: &str) {
    sleep(cx, 150).await;
    draw(window, cx);
    match window.update(cx, |_, window, _| window.render_to_image()) {
        Ok(Ok(image)) => {
            if let Err(error) = image.save(path) {
                eprintln!("cursio: cannot write {path}: {error}");
            }
        }
        Ok(Err(error)) => eprintln!("cursio: cannot render: {error}"),
        Err(error) => eprintln!("cursio: cannot render: {error}"),
    }
}

async fn run(text: &str, window: AnyWindowHandle, view: &Entity<InstallerView>, cx: &mut AsyncApp) -> i32 {
    for (at, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (word, rest) = line.split_once(' ').map_or((line, ""), |(word, rest)| (word, rest.trim()));
        match word {
            "wait" => sleep(cx, rest.parse().unwrap_or(0)).await,
            "wait_for" => {
                let (milliseconds, wanted) = rest.split_once(' ').map_or((rest, ""), |(number, wanted)| (number, wanted.trim()));
                let until = Instant::now() + Duration::from_millis(milliseconds.parse().unwrap_or(10_000));
                loop {
                    let said = view.read_with(cx, |view, _| view.shown.text());
                    if said.contains(wanted) {
                        break;
                    }
                    if Instant::now() > until {
                        eprintln!("cursio: install script line {}: the window never said `{wanted}`; it said `{}`", at + 1, said.replace('\n', " | "));
                        return 3;
                    }
                    sleep(cx, 25).await;
                }
            }
            "show" => match event_of(rest) {
                Some(event) => {
                    view.update(cx, |view, cx| {
                        view.by_hand = true;
                        view.shown = super::shown(&event);
                        cx.notify();
                    });
                }
                None => {
                    eprintln!("cursio: install script line {}: no state called `{rest}`", at + 1);
                    return 2;
                }
            },
            "look" => {
                let appearance = if rest == "dark" { Appearance::Dark } else { Appearance::Light };
                let look = Theme::from_scheme(theme::schemes::default_for(appearance));
                cx.update(|cx| theme::apply_component_theme(&look, cx));
                view.update(cx, |view, cx| {
                    view.theme = look;
                    cx.notify();
                });
            }
            "click" => {
                let ask = [Ask::TryAgain, Ask::OpenFromImage].into_iter().find(|ask| ask.name() == rest);
                match ask {
                    Some(ask) => {
                        view.update(cx, |view, cx| view.press(ask, cx));
                    }
                    None => {
                        eprintln!("cursio: install script line {}: no button called `{rest}`", at + 1);
                        return 2;
                    }
                }
            }
            "shot" => shot(&window, cx, rest.split_whitespace().next().unwrap_or("cursio-install.png")).await,
            "describe" => {
                draw(&window, cx);
                let said = view
                    .read_with(cx, |view, _| {
                        let asks: Vec<&str> = view.shown.asks.iter().map(|ask| ask.name()).collect();
                        let bar = view.shown.bar.map_or("none".to_string(), |bar| format!("{:.0}", bar * 100.0));
                        format!("headline={}\nline={}\nbar={bar}\nasks={}\nproblem={}\n", view.shown.headline, view.shown.line, asks.join(","), view.shown.problem)
                    });
                if let Err(error) = std::fs::write(rest, said) {
                    eprintln!("cursio: cannot write {rest}: {}", crate::io_words::why(&error));
                }
            }
            "end" | "quit" => break,
            other => {
                eprintln!("cursio: install script line {}: no step called `{other}`", at + 1);
                return 2;
            }
        }
    }
    0
}
