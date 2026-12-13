//! Who says the plain words of the window itself ("Copied", a refusal, an error). The line at the foot of the window says them to a person
//! who is there to read it. The system says them, as a banner titled Cursio, only to a person who is not, and only while the Banners
//! switch is on. Never both: a banner over a window that shows the same line says one thing twice, and a banner that the switch was
//! meant to stop says it against what the person chose.

use super::*;

/// Where one line of the window's own goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Voice {
    /// The line at the foot of the window says it (an error stays there until it is put away, a fact goes on the Notices list).
    pub window: bool,
    /// The system says it, as a banner.
    pub banner: bool,
}

/// `window_active`: the window has the keyboard. `source_in_front`: the Computer that said it is the one that the window shows now.
/// `banners`: the Banners switch. A person who looks at the window that said it has the line there. When no banner will be told
/// (switched off), the window says it anyway, so that nothing is lost: the person finds it, or the list of Notices, when he is back.
pub(super) fn voice(window_active: bool, source_in_front: bool, banners: bool) -> Voice {
    let looks = window_active && source_in_front;
    Voice { window: looks || !banners, banner: banners && !looks }
}

impl Shell {
    /// Says `text` (a fact, or an error that stays) where `voice` says, for what the Computer `source` told. A banner that the system was
    /// not told (another of Cursio's own came a moment before it) leaves the line to the window, so that it is not lost.
    pub(super) fn say_own_words(&mut self, source: &Entity<Workspace>, text: &str, error: bool, window: &Window, cx: &mut Context<Self>) {
        let in_front = self.workspace().as_ref() == Some(source);
        let voice = voice(notify::window_active(window), in_front, self.config.notifications.enabled);
        let told = voice.banner && self.notifier.announce(tr!("Cursio"), text, cx);
        if voice.window || !told {
            let text = text.to_string();
            source.update(cx, |workspace, cx| if error { workspace.notice_error(text, cx) } else { workspace.tell(text, cx) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Window with the keyboard, Computer in front, Banners on: (window, banner) of each case. The line is said once, by whoever the person is
    /// near; with Banners off the system says nothing and the window says it whoever looks.
    #[test]
    fn one_voice_for_one_line() {
        const WINDOW: Voice = Voice { window: true, banner: false };
        const BANNER: Voice = Voice { window: false, banner: true };
        let table = [
            // (window_active, source_in_front, banners, said)
            (true, true, true, WINDOW),
            (true, true, false, WINDOW),
            (true, false, true, BANNER),
            (true, false, false, WINDOW),
            (false, true, true, BANNER),
            (false, true, false, WINDOW),
            (false, false, true, BANNER),
            (false, false, false, WINDOW),
        ];
        for (active, front, banners, said) in table {
            assert_eq!(voice(active, front, banners), said, "window {active}, in front {front}, banners {banners}");
        }
    }

    #[test]
    fn no_line_goes_to_both_while_banners_are_on() {
        for active in [true, false] {
            for front in [true, false] {
                let said = voice(active, front, true);
                assert!(said.window != said.banner, "exactly one voice: window {active}, in front {front}");
            }
        }
    }

    #[test]
    fn a_line_is_never_lost() {
        for active in [true, false] {
            for front in [true, false] {
                for banners in [true, false] {
                    let said = voice(active, front, banners);
                    assert!(said.window || said.banner, "window {active}, in front {front}, banners {banners}");
                }
            }
        }
    }
}
