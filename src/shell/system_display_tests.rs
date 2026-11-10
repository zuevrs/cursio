//! The window follows what the system says of transparency while it is open (`build213`, `Shell::display_told`): with Transparency effects off, Battery saver or high contrast
//! (Reduce transparency, on a Mac) it is dressed again at once as the solid Classic look, and as it was when the system says none. The shell is GPUI's test platform over a
//! session that is closed; a test says what the system says, and puts it back to saying nothing.

use super::*;
use crate::access::{self, Display};
use crate::config::{Config, InterfaceStyle, State};
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// What the system says of the test is nothing, whatever a test did before it failed: the two switches are the program's own, and a test puts them back.
struct SaysNothing;

impl Drop for SaysNothing {
    fn drop(&mut self) {
        access::tell(Display::default());
    }
}

fn opened(cx: &mut TestAppContext, config: Config) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

fn the_system_says(cx: &mut TestAppContext, o: &Opened, said: Display) -> bool {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.display_told(said, window, cx))).expect("the window is open")
}

/// Whether the window wears the Glass look now, and what it is made of.
fn glass_worn(cx: &mut TestAppContext, o: &Opened) -> bool {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).theme.glass)
}

fn the_words(less: bool) -> Display {
    Display { increase_contrast: false, reduce_transparency: less }
}

#[gpui_kit::test]
fn the_window_falls_back_to_the_solid_look_at_once_and_comes_back_when_the_system_says_so_with_no_restart(cx: &mut TestAppContext) {
    let _nothing = SaysNothing;
    let o = opened(cx, Config { interface_style: InterfaceStyle::Glass, glass: true, ..Config::default() });
    // Where the desktop can show through (a Mac; Windows from the build that blurs it) the window wears the Glass look, and it is dressed Classic while the system asks for less.
    let can = crate::theme::glass_supported();
    assert_eq!(glass_worn(cx, &o), can, "as it was opened, with nothing asked of the system");
    assert!(the_system_says(cx, &o, the_words(true)), "the system now says less transparency: that is a change");
    assert!(!glass_worn(cx, &o), "the window is the solid Classic look as soon as it is told");
    assert!(!the_system_says(cx, &o, the_words(true)), "told the same again, nothing changes and nothing is redrawn");
    assert!(the_system_says(cx, &o, the_words(false)), "the switch is turned back: that is a change");
    assert_eq!(glass_worn(cx, &o), can, "and the window is as it was, with no restart");
    assert!(!the_system_says(cx, &o, the_words(false)));
}

#[gpui_kit::test]
fn the_file_keeps_its_word_whatever_the_system_says(cx: &mut TestAppContext) {
    let _nothing = SaysNothing;
    let o = opened(cx, Config { interface_style: InterfaceStyle::Glass, glass: true, ..Config::default() });
    the_system_says(cx, &o, the_words(true));
    let kept = o.shell.read_with(cx, |shell, _| (shell.config.interface_style, shell.config.glass));
    assert_eq!(kept, (InterfaceStyle::Glass, true), "the key stays as the person set it: the window is solid, and the file is not written");
}

#[gpui_kit::test]
fn a_classic_window_is_never_glass_whatever_the_system_says(cx: &mut TestAppContext) {
    let _nothing = SaysNothing;
    let o = opened(cx, Config::default());
    for less in [true, false, true, false] {
        the_system_says(cx, &o, the_words(less));
        assert!(!glass_worn(cx, &o), "less transparency {less}: Classic stays Classic");
    }
}