//! The folder of the looks that a person writes by hand (`schemes/NAME.toml`, build101 t3) is listened to while the window is open: a
//! file saved in it is a look of the picker within about a second, a look that the window wears is put on again with its new colours,
//! and a mistake in a file is told as a mistake of the config is, with its line and its column, while the look stays as it was.
//! The reading is `theme::custom::reload` (one for the whole program, as the list is), the listening is `watch::start_schemes`.

use super::*;
use crate::watch;

/// The listening to the folder of looks, for as long as the window lives.
#[derive(Default)]
pub(super) struct Listening {
    _watch: Option<watch::Watch>,
    /// Whether the folder itself is what is listened to, and not the folder above it, which waits for the folder to be made.
    inside: bool,
    _task: Option<Task<()>>,
}

/// How a mistake that is new is told, in the corner of the pane that has the keyboard: where in the file, and that the look is still
/// what it was when there was one.
fn told(mistake: &theme::custom::Mistake) -> String {
    let (stem, text) = (&mistake.stem, &mistake.text);
    match (text.starts_with("line "), mistake.kept) {
        (true, true) => tr_f!("{stem}.toml has a mistake at {text}; the look stays as it was", stem = stem, text = text),
        (true, false) => tr_f!("{stem}.toml has a mistake at {text}", stem = stem, text = text),
        (false, true) => tr_f!("{stem}.toml has a mistake: {text}; the look stays as it was", stem = stem, text = text),
        (false, false) => tr_f!("{stem}.toml has a mistake: {text}", stem = stem, text = text),
    }
}

/// The first mistake that is new and how many looks have one besides: `and 1 more look has a mistake` for one, `and 2 more looks have a mistake` for two.
pub(super) fn more_told(first: String, more: usize) -> String {
    tr_n!(more, "{first}; and {n} more look has a mistake", "{first}; and {n} more looks have a mistake", first = first)
}

impl Shell {
    /// Begins to listen to the folder of looks, or begins again where it is now (made while the window was open, which is what the
    /// wake that finds it there asks for). Not in the tests of the crate: a window test that wants the wake calls `schemes_woken`.
    pub(super) fn watch_schemes(&mut self, window: &Window, cx: &mut Context<Self>) {
        if cfg!(test) {
            return;
        }
        let dir = crate::import::schemes_dir();
        self.schemes_listening = match watch::start_schemes(&dir) {
            Ok((watch, mut woken, inside)) => {
                let task = cx.spawn_in(window, async move |this, cx| {
                    while woken.next().await.is_some() {
                        if this.update_in(cx, |this, window, cx| this.schemes_woken(window, cx)).is_err() {
                            break;
                        }
                    }
                });
                Listening { _watch: Some(watch), inside, _task: Some(task) }
            }
            Err(why) => {
                log::info!("the looks in {} are not listened to: {why}", dir.display());
                Listening::default()
            }
        };
    }

    /// Something in the folder of looks changed. The folder is read again, once for the whole program, and every machine's window wears
    /// what it is meant to wear as the list now says it. A name that `theme = "..."` says may have had no file when the config was read
    /// and has one now (or the other way round): the config is read for that word, and only that is taken up.
    pub(super) fn schemes_woken(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dir = crate::import::schemes_dir();
        let before = theme::custom::mistakes();
        for problem in theme::custom::reload(&dir) {
            eprintln!("cursio: a look in the folder of looks: {problem}");
        }
        // The file is read as the poll reads it, and a file with a mistake in it names no look: the theme in use stays (the poll tells the mistake, and
        // the defaults that the start would make of such a file are not what to put on a window that is open).
        if let Ok(fresh) = settings_read::settings_file_now(crate::termfont::installed(cx))
            && fresh.theme != self.config.theme
        {
            let mut config = self.config.clone();
            config.theme = fresh.theme;
            self.apply_config(config, window, cx);
        }
        for machine in &self.list {
            if let Slot::Ready { workspace, .. } = &machine.slot {
                workspace.update(cx, |workspace, cx| {
                    workspace.relook(window, cx);
                    workspace.relook_agent_windows(cx);
                });
            }
        }
        // A mistake that is new, or that says something else than it did, is told in the window: the person is in an editor, and the
        // look stays as it was. The first is said, and how many more there are.
        let now = theme::custom::mistakes();
        let new: Vec<&theme::custom::Mistake> = now.iter().filter(|mistake| !before.contains(mistake)).collect();
        if let Some(first) = new.first() {
            let said = match new.len() {
                1 => told(first),
                more => more_told(told(first), more - 1),
            };
            if let Some(workspace) = self.workspace() {
                workspace.update(cx, |workspace, cx| workspace.say_here_error(said, cx));
            }
        }
        // The folder was made while the window was open: it is listened to itself from now on.
        if !self.schemes_listening.inside && dir.is_dir() {
            cx.spawn_in(window, async move |this, cx| {
                let _ = this.update_in(cx, |this, window, cx| this.watch_schemes(window, cx));
            })
            .detach();
        }
        cx.notify();
    }
}
