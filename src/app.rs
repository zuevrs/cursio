//! The window: opening it, its keys and its menus, and handing it to GPUI.

use crate::actions::*;
use crate::config::{self, Config, State, ThemeChoice};
#[cfg(target_os = "macos")]
use crate::macos;
use crate::session::Session;
use crate::shell::Shell;
use crate::theme::{self, Appearance, SchemeIn};
use crate::{access, assets, backdrop, controls, harness, rail_ui, summon, swap_keys, widgets};
use futures::StreamExt as _;
use gpui_kit::{
    AppContext as _, Bounds, KeyBinding, Menu, MenuItem, OsAction, SystemMenuType, TitlebarOptions,
    WindowAppearance, WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions, point,
    px, size,
};

/// Environment variables win over the file: handy for trying something once.
pub(crate) fn apply_environment(config: &mut Config) {
    if let Ok(family) = std::env::var("CURSIO_FONT") {
        config.font.family = family;
        config.font.family_named = true;
    }
    if let Some(size) = std::env::var("CURSIO_FONT_SIZE").ok().and_then(|v| font_size_of(&v)) {
        config.font.size = size;
    }
    if let Some(lines) = std::env::var("CURSIO_SCROLLBACK").ok().and_then(|v| v.parse::<usize>().ok()) {
        config.terminal.scrollback = lines.min(100_000);
    }
    if std::env::var("CURSIO_OPTION_AS_META").as_deref() == Ok("0") {
        config.terminal.option_as_meta = false;
    }
    if let Some((width, height)) = std::env::var("CURSIO_SIZE").ok().and_then(|v| window_size_of(&v)) {
        config.window.width = width;
        config.window.height = height;
    }
}

/// The config as the file says it now, with what the environment says over it, and what is wrong with the file where it was not read whole.
pub(crate) fn loaded_config() -> (Config, Option<String>) {
    let (mut config, problem) = Config::load();
    if let Some(problem) = &problem {
        eprintln!("cursio: {problem}");
    }
    apply_environment(&mut config);
    (config, problem)
}

/// The config as the file says it now, with what the environment says over it.
pub(crate) fn reloaded_config() -> Config {
    loaded_config().0
}

/// What the first window says of a `config.toml` that was not read whole. A file with a value left out is used for the rest, and its line says so itself; one that is not
/// TOML, or could not be read, is not used at all, and the line says what that leaves and that the file is left as it is (the editor of the settings does not write over it).
pub(crate) fn config_start_words(problem: &str) -> String {
    config_words_for(problem, &crate::config::config_path_text())
}

/// `config_start_words` for the file at `place`: what is wrong comes first and where the file is last. The window cuts a notice to its width (the button beside it shows the
/// whole), and the path of a file in a home folder is most of that width, so a line that began with it showed a path and none of what was wrong.
fn config_words_for(problem: &str, place: &str) -> String {
    // What comes after the place and a colon is the cause: a mistake in the file (`PLACE: line 8, column 12: ...`) or why the file could not be read (`cannot read PLACE: permission was denied`).
    let Some(cause) = problem.split_once(place).and_then(|(_, rest)| rest.strip_prefix(": ")) else {
        // Not the shape that `Config::load` gives a mistake or a file that could not be read: its own line, as it was said.
        return if problem.ends_with(crate::config::REST_IS_USED) {
            problem.to_string()
        } else {
            tr_f!("{problem}. Cursio started with its own settings and left the file as it is", problem = problem)
        };
    };
    if problem.ends_with(crate::config::REST_IS_USED) {
        tr_f!("Settings file, {cause} ({place})", cause = cause, place = place)
    } else {
        tr_f!("Settings file, {cause}. Cursio started with its own settings and left the file as it is ({place})", cause = cause, place = place)
    }
}

/// What a window of Cursio is opened with, the first one and the window of an agent that was taken out of it alike (`workspace::agent_window`): the bar that the window
/// draws itself, the system's buttons in the middle of it, the glass or the solid ground that the look asks for, the least size and the name that the system groups
/// the windows by. One place, so that a second window is dressed as the first is and a change to how a window opens is made once.
pub(crate) fn window_options(config: &Config, window_bounds: WindowBounds, display_id: Option<gpui_kit::DisplayId>, focus: bool, show: bool) -> WindowOptions {
    let glass = access::glass_on(config.interface_style.is_glass());
    // Windows: what the system draws behind the window, from the build, the style and what the system says of see-through windows (`backdrop`). Solid on every other system.
    let behind = backdrop::chosen(config.interface_style);
    WindowOptions {
        window_bounds: Some(window_bounds),
        display_id,
        titlebar: Some(TitlebarOptions {
            title: Some(tr!("Cursio").into()),
            appears_transparent: true,
            // The lights keep their place in the bar: they are centred on its middle, so it follows the bar's height; `lights_fit` is the rule one row shares. The system does not scale
            // them and the bar does (`BAR_HEIGHT` is design points), so the middle is told in real points at the scale that the config names (b1010). The window does not exist
            // yet to say how big the system draws the buttons, so this is for the usual size: the first frame reads the real one and puts them again (`put_the_lights`).
            traffic_light_position: Some({
                let middle = crate::scale::lens_for(crate::workspace::BAR_HEIGHT / 2.0, config.ui_scale);
                let (left, top, _) = crate::workspace::lights_fit(middle, crate::sidebar::reveal::LightsSize::USUAL);
                point(px(left), px(top))
            }),
        }),
        focus,
        show,
        kind: WindowKind::Normal,
        window_background: if glass && theme::glass_blurs() {
            WindowBackgroundAppearance::Blurred
        } else if cfg!(windows) {
            // The window of Windows is solid unless the system draws a material behind it: `caption::wrap` lays the look's ground under everything, and a transparent window
            // that has no material makes the system blend it with the desktop (`backdrop`).
            behind.appearance()
        } else {
            WindowBackgroundAppearance::Transparent
        },
        window_min_size: Some(size(px(560.0), px(360.0))),
        app_id: Some("cursio".into()),
        app_owns_titlebar_drag: true,
        ..Default::default()
    }
}

pub fn run() {
    crate::start_log::begin();
    crate::start_log::once("run");
    crate::logging::init();
    // The window's own log (`window.log`, build137 t5): what happened to this window, for a person who finds it black or gone. A scripted run is a
    // test and leaves nothing behind.
    if std::env::var_os("CURSIO_SCRIPT").is_none() {
        crate::window_log::start();
        // Windows: git is looked for now, and a PC without it is told where to get it, in the log and in the terminal that the program runs in. A
        // start by double-click has no console to show it in (`os_console` lets it go), so there only the log has it (`win_git`).
        crate::win_git::look_at_start();
    }
    // Before anything of the person's is read (the settings, the layout, a plugin), this start is written down against its build. The third start of a build whose last two never got to a working
    // window offers a way out first, and where the person chooses another start than this one, this one ends here (`launch_record`, `recovery`).
    use crate::win_install::beside::Startup;
    let startup = if cfg!(windows) && crate::launch_record::counts_this_start() {
        crate::win_install::beside::startup(crate::update_tried::read(), crate::launch_record::failed_since)
    } else {
        Startup::Normal
    };
    if startup == Startup::Reopened {
        return;
    }
    if let crate::launch_record::Begin::Offer(offer) = crate::launch_record::begin() {
        match crate::recovery::offer(offer) {
            crate::recovery::Then::End => return,
            crate::recovery::Then::Start => crate::launch_record::begin_anyway(),
        }
    }
    // The looks that came from other terminals (`cursio import`) and those a person wrote by hand are read before anything is dressed in one.
    for problem in theme::custom::reload(&crate::import::schemes_dir()) {
        eprintln!("cursio: a look in the folder of looks: {problem}");
    }
    let (config, config_problem) = loaded_config();
    // What the libraries say is kept in the window's log from the level that the file names (`log_level`), and again whenever the file changes (`Shell::apply_config`).
    crate::logging::keep(config.log_level);

    // A scripted run is a test: it must not touch the user's sessions, take
    // the keyboard, or leave anything behind.
    let scripted = std::env::var_os("CURSIO_SCRIPT").is_some();
    let persistent = match std::env::var("CURSIO_PERSIST").as_deref() {
        Ok("1") => true,
        Ok("0") => false,
        _ => !scripted,
    };
    // The weight of the window's text on a Mac (`font_smoothing`, b2899): the app's own preference is put in or taken out BEFORE the first glyph is drawn, since the text system reads it once. A scripted run
    // is a test and writes nothing into the preferences of the system, which are the person's.
    if !scripted {
        crate::font_smoothing::apply(config.font_smoothing);
    }
    // A server that could not be reached is told on the command line, and in the window as well (`Workspace::tell_no_server`): the person who opens Cursio from the Dock never sees
    // the line, and finds out that nothing is kept only when it is gone.
    crate::start_log::once("config_read");
    let (session, no_server) = connect_or_inside(persistent, Session::connect);
    crate::start_log::once("server_connected");
    // Window control starts closed (the person's Go in a Thread is what opens it) and never in a scripted run.
    #[cfg(any(target_os = "macos", windows))]
    if !scripted {
        crate::workspace::attended_front::start(&session);
    }
    if let Some(error) = &no_server {
        eprintln!(
            "cursio: the session server is not available ({error}); \
             programs will end with this window"
        );
    }
    let state = if session.persistent() {
        State::load()
    } else {
        State::default()
    };
    crate::start_log::once_with("state_loaded", state.tabs.len());
    // A server of the window's own ends with the process, and the kernel hangs up the terminal of every pane at that very moment, while
    // the programs on them may be asking it something in their own handlers of the hang-up (macOS 26.5.1 went down on that four times).
    // So the programs are hung up on first, here, and given the time to go.
    let ends_with_the_window = (!session.persistent()).then(|| session.clone());

    // What the shortcut and the menu bar icon ask for comes from the system's
    // event loop, and is carried out in the app.
    let (commands, mut asked) = futures::channel::mpsc::unbounded();
    summon::install(commands);
    // ssh's own names are read now, out of the window's way, so that the palette and the settings have them the first
    // time they are opened (`machines::KeptHosts`).
    std::thread::spawn(|| drop(crate::machines::read_ssh_hosts()));
    // The adapter of each npm agent that the person has, and has on (not hidden, and opening as a Thread), is put on this computer now, quietly and at a low priority, so that the first Thread of
    // that agent does not wait for npm (`adapters::install_ahead`, build81 b4). Not in a scripted window: it never reaches for the network, and not on a first launch, where nothing is fetched
    // before the person has said which agent is theirs (`ahead::startup_set`).
    if let Some(on) = crate::adapters::ahead::startup_set(&config, crate::welcome::seen()) {
        crate::adapters::install_ahead(on);
    }

    let application = harness::application(scripted).with_assets(assets::Assets);
    crate::start_log::once("platform_made");
    // The Dock icon was clicked while the window was away.
    application.on_reopen(|_| summon::send(summon::Command::Show));
    // A folder was dropped on the Dock icon, or given to the app by Finder or by `open -a Cursio FOLDER`: it is queued for the window,
    // which opens it as `cursio PATH` does (`open_paths.rs`).
    application.on_open_urls(|urls| crate::open_paths::hand_over_urls(&urls));
    // A press on a result of Spotlight (`spotlight`, b2583) comes to the application's delegate, which GPUI makes when the application runs and which does not know of it: the method that answers is added to its class now.
    #[cfg(target_os = "macos")]
    if !scripted {
        crate::spotlight::hear_selection();
    }
    application.run(move |cx| {
        crate::start_log::once("launched");
        // The list of the font families is made while the kit starts and the window is made (`termfont::installed` is where the first frame asks for it).
        crate::termfont::list_ahead(cx);
        gpui_kit::init(cx);
        crate::start_log::once("kit_ready");
        // Windows posts a banner only for a program that has told GPUI who it is (`os_identity`): told here, before any window could ask for one.
        #[cfg(windows)]
        crate::os_identity::tell_gpui(cx);
        // What the system says of contrast and transparency is read now, once; the file's word for motion is taken (`access.rs`).
        access::start(config.reduce_motion);
        // What a screen share would show (`hide_private`) is read by the drawings from the app (`privacy::hidden`): told now, and again each time the file changes (`Shell::apply_config`).
        cx.set_global(crate::privacy::Hidden(config.hide_private));
        // Windows' "Always show scroll bars" is read now, and again each time the window comes to the front (`Shell::activation_changed`).
        #[cfg(all(windows, not(feature = "offscreen")))]
        access::set_bars(cx.should_auto_hide_scrollbars());
        // What the system says of motion has been read into the app by now.
        widgets::follow_the_system(cx);
        // The readout of the frames, on request (`CURSIO_FRAME_LOG`). A scripted run has none.
        if !scripted {
            crate::frame_log::start(cx);
        }
        // The window draws again when an answer that it keeps (where a program is) came in after the draw that read the one before.
        crate::kept_wake::start(cx);
        // A scripted run takes its pictures a moment after, and wants them of how things end up: what glides in the
        // kit's own widgets (the knob of a switch, the raised one of a row of choices) is still there too, unless the
        // run was asked to show motion.
        if !widgets::moves() {
            cx.set_reduce_motion(true);
            theme::sync_scrollbar_motion(cx);
        }

        if let Some(session) = ends_with_the_window {
            cx.on_app_quit(move |_| {
                session.shutdown();
                // The server hangs every program up, waits 250 ms, and ends what is left of them.
                std::thread::sleep(std::time::Duration::from_millis(300));
                async {}
            })
            .detach();
        }
        // The system's drawing of a PDF stays in the process for a second after the last page, and a process that ends with it in ends in the graphics
        // driver (Windows, `pdf_pages`): it goes out before the window does. Not a Mac's, which keeps nothing of it.
        cx.on_app_quit(|_| {
            crate::pdf_pages::leave();
            async {}
        })
        .detach();
        // A fetch of an adapter that goes on in the background ends with the window: npm is in a group of its own and would go on after it.
        cx.on_app_quit(|_| {
            crate::adapters::ahead::end_all();
            async {}
        })
        .detach();
        // The ssh of a port forward is a program of its own that holds a port of this computer: it is let go of whichever way Cursio ends (the window's close
        // button and the system's Quit as well as the menu's), where the menu's Quit alone told the forwards to end and went on to quit at once.
        cx.on_app_quit(|_| {
            crate::forward::stop_all();
            async {}
        })
        .detach();
        // The rows that Threads gave to files (`chat::Rows`) are the window's own and go with it, whichever way it ends.
        cx.on_app_quit(|_| {
            crate::chat::remove_home_folder();
            async {}
        })
        .detach();
        // The end of the window, and the Mac's sleep and wake, are told to the window's own log. The sleep handler only records: the platform gives the
        // process a short time before it suspends.
        if !scripted {
            cx.on_app_quit(|_| {
                crate::window_log::ended();
                // The window ends by the person's choice: a start that has not been shown to work is not held against its build, and the folder of a safe start goes (`launch_record`, `recovery`).
                crate::launch_record::quit_by_choice();
                crate::recovery::end_safe_start();
                async {}
            })
            .detach();
            cx.on_system_sleep(|_| crate::window_log::note("the Mac is going to sleep")).detach();
            cx.on_system_wake(|_| {
                crate::window_log::note("the Mac woke");
                crate::returns::note(crate::returns::Signal::Woke);
            })
            .detach();
        }
        // A Quit that the window in front has no line for (the settings, an agent taken out, the Quick Terminal's panel, no window) is the first window's, with its questions.
        crate::shell::route_quit(cx);
        cx.on_action(|_: &Hide, cx| cx.hide());
        cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
        cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
        cx.on_action(|_: &OpenConfigFile, _| {
            if let Err(error) = crate::config::open_settings() {
                eprintln!("cursio: cannot open the settings: {}", crate::io_words::why(&error));
            }
        });
        cx.on_action(|_: &OpenGuide, cx| crate::guide::open(cx));
        // A line of the menu on the app's icon is pressed with no window in front to take it, and the Dock draws a line only where the program as a whole hears its action.
        cx.on_action(|pick: &DockPick, _| {
            if let Some(act) = crate::dock_menu::Act::read(&pick.0) {
                crate::dock_menu::pressed(act);
            }
        });
        cx.on_action(|_: &About, _| {
            #[cfg(target_os = "macos")]
            crate::macos::show_about();
        });
        // `[terminal] swap_ctrl_cmd`: said once, here, before the shortcuts are bound; what the component library bound in
        // `gpui_kit::init` is its own text fields' and is left as the system sends it, and Cursio's own are turned over.
        swap_keys::set(config.terminal.swap_ctrl_cmd);
        let library_keys = cx.key_bindings().borrow().bindings().len();
        bind_keys_with(cx, &config.keys);
        if swap_keys::on() {
            swap_keys::swap_bindings(cx, library_keys);
        }
        // The twins of the chords that the layout in use cannot type as written (the French `&` for `cmd-1`, the `}` that Shift and `]` make), after the
        // swap: they are written for it, and bound again each time the keyboard layout changes (`app/layout_keys.rs`).
        layout_keys::follow(cx, library_keys);
        crate::start_log::once("keys_bound");
        set_menus(cx);
        crate::workspace::agent_window::install(cx);
        cx.on_window_closed(|cx, _| {
            // The rail's windows are not what keeps Cursio going, and neither are the windows of agents that were taken out of the window that is closed: they go with it, and what they
            // hold is saved in its layout as tabs (`workspace::agent_window`). The settings window is not either: it is for the window that it changes.
            if cx.windows().iter().all(|window| {
                rail_ui::is_panel(window.window_id())
                    || crate::workspace::agent_window::is_agent(window.window_id(), cx)
                    || crate::shell::settings_window::is_settings(window.window_id(), cx)
            }) {
                cx.quit();
            }
        })
        .detach();
        // The glass that a window kept, behind everything and under its panes, goes with the window, which is no longer there to be asked for it (`macos::prepare_window`, `macos::place_pane_glass`).
        #[cfg(target_os = "macos")]
        cx.on_window_closed(|_, window| macos::forget_glass(window)).detach();
        // What the registries of the caption's pill and of the bar's rows kept of a window goes with it (`caption::pill::forget_closed_windows`).
        crate::caption::pill::forget_closed_windows(cx);
        // The boxes that go sideways, which a window's last frame offered, go with it (`sideways::forget_closed_windows`).
        crate::sideways::forget_closed_windows(cx);

        // What the window opens in: a test's word (`CURSIO_THEME`), else what was picked last time (a scheme's id,
        // `dark` or `light`), else what the file says; the system's light or dark when none of them says.
        let system = match cx.window_appearance() {
            WindowAppearance::Dark | WindowAppearance::VibrantDark => Appearance::Dark,
            _ => Appearance::Light,
        };
        let picked = |word: Option<String>| {
            word.map(|word| ThemeChoice::from_word(&word)).filter(|choice| *choice != ThemeChoice::Auto)
        };
        let scheme = picked(std::env::var("CURSIO_THEME").ok())
            .or_else(|| picked(state.appearance.clone().filter(|_| session.persistent())))
            .unwrap_or(config.theme)
            .scheme_in(system, config.theme_pair());
        let glass = access::glass_on(config.interface_style.is_glass());
        // Windows: what the system draws behind the window, from the build, the style and what the system says of see-through windows (`backdrop`). Solid on every other system.
        let behind = backdrop::chosen(config.interface_style);
        let look = theme::Theme::from_scheme(scheme);
        // The family that the words of the window are drawn in, when the file names one (`ui_font`): it is kept, and the theme is painted with it.
        theme::set_window_font(&config.ui_font, cx);
        theme::apply_component_theme(&(if glass { look.glassy_with(crate::glass_style::strength().moved(config.glass_amount.0)) } else { look }).on(behind.backdrop()), cx);
        controls::tune(cx);
        theme::sync_scrollbar_motion(cx);
        crate::start_log::once("theme_applied");

        let window_size = (config.window.width, config.window.height);
        let saved = match env_pair("CURSIO_POS") {
            Some(_) => None,
            None => saved_place(&state, session.persistent(), cx),
        };
        let bounds = match env_pair("CURSIO_POS") {
            Some((x, y)) => Bounds::new(
                point(px(x), px(y)),
                size(px(window_size.0), px(window_size.1)),
            ),
            None => saved
                .as_ref()
                .map(|place| place.bounds)
                .unwrap_or_else(|| Bounds::centered(None, size(px(window_size.0), px(window_size.1)), cx)),
        };
        let maximized = saved.as_ref().is_some_and(|place| place.maximized);
        // Off (`show_window_on_launch`), Cursio starts in the background: the window is made, but neither put on the screen nor given the keyboard, and the app does not come to the front
        // (`shell/launch.rs`). The shell is told the same, so that a click on the icon or the shortcut brings the window as it brings one that was sent away.
        let opens = crate::shell::launch::opens_the_window(&config, scripted, scripted || crate::welcome::seen());
        // A window that was maximized opens so, over the place it goes back to when it is made normal (`WindowBounds::Maximized` is that place).
        let placed = if maximized { WindowBounds::Maximized(bounds) } else { WindowBounds::Windowed(bounds) };
        // The screen that the place is on, which the system is told (a Mac counts the place from the corner of it, and Windows checks the place against the main screen unless told).
        let options = window_options(&config, placed, saved.and_then(|place| place.display), !scripted && opens, opens);

        let opened = theme::open_window(options, cx, |window, cx| {
            #[cfg(target_os = "macos")]
            macos::prepare_window(window, scheme.family, look.tint);
            // Display P3 is what a window has without being told (`display_p3` is on unless the file turns it off); only an off needs the layer told, before the first frame.
            #[cfg(target_os = "macos")]
            if !config.terminal.display_p3 {
                macos::set_display_p3(window, false);
            }
            #[cfg(windows)]
            backdrop::wear(window, behind, scheme.family == Appearance::Dark, look.tint);
            crate::start_log::once("window_made");
            let shell =
                cx.new(|cx| Shell::new(scheme, config, session, state, scripted, window, cx));
            crate::start_log::once("shell_made");
            // Whatever ends the window, what it keeps is written down first.
            window.on_window_should_close(cx, {
                let shell = shell.downgrade();
                move |window, cx| {
                    shell
                        .update(cx, |shell, cx| shell.closing(window, cx))
                        .unwrap_or(true)
                }
            });
            shell
        });
        crate::start_log::once("window_opened");
        let (window, shell) = match opened {
            Ok(opened) => opened,
            Err(error) => {
                eprintln!("cursio: could not open a window: {error:#}");
                cx.quit();
                return;
            }
        };
        if !scripted {
            if opens {
                cx.activate(true);
            }
            // A window that is shown and draws nothing (b945): after a wake, a display change and a change to visible it is looked at, told in the
            // window's log and nudged. A scripted run has no display link of a screen to be left stopped.
            crate::frame_watch::install(window, cx);
            // A window that does not answer for five seconds has the stacks of the process sampled before a person quits it (`hang_watchdog.rs`, b2026).
            #[cfg(target_os = "macos")]
            crate::hang_watchdog::start(cx);
            // The Threads are given to the index of Spotlight a little after the start, and again whenever the list has changed (`spotlight.rs`, b2583).
            #[cfg(target_os = "macos")]
            crate::spotlight::keep(cx);
        }
        // A window that has stood for a while and whose program still turns has worked: its build is not on trial any longer. The end of the wait is carried out by the window's own thread, so a window
        // that hangs never gets there (`launch_record`).
        cx.spawn(async move |cx| {
            cx.background_executor().timer(crate::launch_record::HEALTHY_AFTER).await;
            if startup != Startup::Blocked {
                crate::launch_record::healthy();
                if cfg!(windows) && crate::update_tried::read().as_deref() == Some(env!("CARGO_PKG_VERSION")) {
                    crate::win_install::beside::healthy();
                }
                crate::update_tried::reached();
            }
        })
        .detach();
        // A window that was started safe (`recovery`) says so once, as a line that goes away by itself.
        let update_notice = match startup {
            Startup::Restored => Some(tr!("The update failed to start. Cursio reopened the previous version.")),
            Startup::Blocked => Some(tr!("Cursio could not finish update recovery. Close Cursio and reopen it to try again.")),
            _ => None,
        };
        if let Some(words) = update_notice.or_else(crate::recovery::safe_notice) {
            shell.update(cx, |shell, cx| shell.local().update(cx, |workspace, cx| workspace.tell_to_read(words.to_string(), cx)));
        }
        // Where the session server could not be reached the programs end with the window, and the window says so once (`connect_or_inside`).
        if let Some(why) = no_server.as_deref() {
            shell.update(cx, |shell, cx| shell.local().update(cx, |workspace, cx| workspace.tell_no_server(why, cx)));
        }
        // A settings file that was not read whole is told in the window too (`config_start_words`): it was said on the command line only, which the Dock never shows.
        if let Some(problem) = config_problem.as_deref() {
            shell.update(cx, |shell, cx| shell.local().update(cx, |workspace, cx| workspace.tell_config_problem(problem, cx)));
        }
        // Secure Keyboard Entry is the system's and it counts the asks: whatever ends the app, the ask of this window is let go first.
        cx.on_app_quit({
            let shell = shell.downgrade();
            move |cx| {
                let _ = shell.update(cx, |shell, _| shell.leave_secure_input());
                async {}
            }
        })
        .detach();

        cx.spawn({
            let shell = shell.clone();
            async move |cx| {
                while let Some(command) = asked.next().await {
                    let _ = window.update(cx, |_, window, cx| {
                        shell.update(cx, |shell, cx| shell.command(command, window, cx))
                    });
                }
            }
        })
        .detach();
        // `cursio rail status` asks the window what the rail's panels are, and `cursio .` asks it to open a folder
        // (`Shell::door_answer`). The question comes in on a thread of its own
        // and is answered here, where the system's windows may be looked at. A scripted run listens only when it has a
        // home of its own (`CURSIO_HOME`), so that a test never takes the place of a real window's socket.
        if !scripted || std::env::var_os("CURSIO_HOME").is_some() {
            let (questions, mut asked_status) =
                futures::channel::mpsc::unbounded::<(String, std::sync::mpsc::Sender<String>)>();
            let listening = crate::railstatus::serve(move |question| {
                let (reply, answered) = std::sync::mpsc::channel();
                if questions.unbounded_send((question.to_string(), reply)).is_err() {
                    return "the window is closing\n".to_string();
                }
                answered
                    .recv_timeout(std::time::Duration::from_secs(3))
                    .unwrap_or_else(|_| "the window did not answer in time\n".to_string())
            });
            match listening {
                Ok(()) => cx
                    .spawn({
                        let shell = shell.clone();
                        async move |cx| {
                            while let Some((question, reply)) = asked_status.next().await {
                                let text = window
                                    .update(cx, |_, window, cx| shell.update(cx, |shell, cx| shell.door_answer(&question, window, cx)))
                                    .unwrap_or_else(|_| "the window is closing\n".to_string());
                                let _ = reply.send(text);
                            }
                        }
                    })
                    .detach(),
                Err(error) => eprintln!("cursio: `cursio rail status` cannot be answered: {}", crate::io_words::why(&error)),
            }
        }
        // The folders that the system handed over, before the window was there to take them and after, are opened one by one.
        let (to_open, mut asked_to_open) = futures::channel::mpsc::unbounded::<std::path::PathBuf>();
        crate::open_paths::listen(to_open);
        cx.spawn({
            let shell = shell.clone();
            async move |cx| {
                while let Some(path) = asked_to_open.next().await {
                    let _ = window.update(cx, |_, window, cx| {
                        shell.update(cx, |shell, cx| shell.open_path_handed_over(&path, window, cx))
                    });
                }
            }
        })
        .detach();
        // The `cursio://` links that the system handed over, read already (`deeplink`), are done one by one in this Mac's window, as the folders are.
        let (to_open_links, mut asked_to_open_links) = futures::channel::mpsc::unbounded::<crate::deeplink::Handed>();
        crate::open_paths::listen_links(to_open_links);
        cx.spawn({
            let shell = shell.clone();
            async move |cx| {
                while let Some(handed) = asked_to_open_links.next().await {
                    let _ = window.update(cx, |_, window, cx| shell.update(cx, |shell, cx| shell.link_handed_over(handed, window, cx)));
                }
            }
        })
        .detach();
        // What is pressed in the menu on the app's icon (`dock_menu`) is done one by one in the window, as a link is.
        let (to_do, mut asked_to_do) = futures::channel::mpsc::unbounded::<crate::dock_menu::Act>();
        crate::dock_menu::listen(to_do);
        cx.spawn({
            let shell = shell.clone();
            async move |cx| {
                while let Some(act) = asked_to_do.next().await {
                    let _ = window.update(cx, |_, window, cx| shell.update(cx, |shell, cx| shell.dock_picked(act, window, cx)));
                }
            }
        })
        .detach();
        // The microphone on the strip over a shared screen asks the Thread's own dictation for a talk, one press at a time (`shell/strip_voice.rs`).
        let (to_listen, mut asked_to_listen) = futures::channel::mpsc::unbounded::<crate::shell::strip_voice::Ask>();
        crate::shell::strip_voice::listen(to_listen);
        cx.spawn({
            let shell = shell.clone();
            async move |cx| {
                while let Some(ask) = asked_to_listen.next().await {
                    let press = ask.press().clone();
                    // A window that is gone answers nothing: the press is closed, so that the strip is not left waiting for it.
                    if window.update(cx, |_, window, cx| shell.update(cx, |shell, cx| shell.strip_voice(ask, window, cx))).is_err() {
                        press.closed();
                    }
                }
            }
        })
        .detach();
        answer_banners(window, &shell, cx);

        if let Ok(path) = std::env::var("CURSIO_SCRIPT") {
            harness::run(path, shell, window, cx);
        }
    });
}

/// Where the window opens, from what was kept of where it was last time.
struct SavedPlace {
    bounds: Bounds<gpui_kit::Pixels>,
    /// Whether it opens maximized, with `bounds` as the place it goes back to.
    maximized: bool,
    /// The screen that `bounds` is on, said to the system with it: a Mac counts `bounds` from the corner of that screen, and Windows checks it against the main screen unless told.
    display: Option<gpui_kit::DisplayId>,
}

/// A notification was pressed, on its body or on one of its buttons: the shell does what that asks (`Shell::banner_pressed`), in the window that has
/// it. This is the one handler there is (a second registration replaces the first), so it is told once, at the start, and not for each banner.
/// What it is given is only what the system says of the press, the banner's own name and the id of the button when it was a button, so a test hands
/// it a press that no system made (`TestAppContext::simulate_system_notification_response`).
///
/// What the press does to the window is the shell's (`Shell::show`, through `bring_forward`): GPUI's `activate_window`, which on Windows restores a
/// window that is minimized, makes it the active one and asks for the front (`gpui-pre-windows` 0.3.9, `window.rs:815-866`). Windows lets only a
/// program that has just had the person's input take the front, so that call sends a key of its own first (an Alt press and release, which counts
/// as input); when the system still refuses, it flashes the button on the taskbar and leaves the window where it is, and that is all a program
/// can ask. The banner gives the program no grant of the front that this code could count on: the banners of GPUI are the kind whose handler is
/// told from a thread of the system's, and what Windows documents as a grant belongs to a packaged program or to the activation of a COM server.
pub(crate) fn answer_banners(window: gpui_kit::AnyWindowHandle, shell: &gpui_kit::Entity<Shell>, cx: &mut gpui_kit::App) {
    let shell = shell.clone();
    cx.on_system_notification_response(move |response, cx| {
        let _ = window.update(cx, |_, window, cx| {
            shell.update(cx, |shell, cx| shell.banner_pressed(&response.tag, response.action_id.as_deref(), window, cx))
        });
    });
}

/// The session server of this window: the one that keeps the programs of the panes through a quit and a restart when `persistent`, and where it cannot be reached a server
/// inside the window, which ends with it and brings nothing back (no layout is loaded for it). The second comes with the words of the error, so that it is told on the command
/// line and in the window (`Workspace::tell_no_server`); `connect` is `Session::connect`, and a test hands another.
fn connect_or_inside(persistent: bool, connect: impl Fn(bool) -> std::io::Result<Session>) -> (Session, Option<String>) {
    match connect(persistent) {
        Ok(session) => (session, None),
        Err(error) => (connect(false).expect("a server inside the window"), Some(crate::io_words::why(&error))),
    }
}

/// Where the window was last time, if that place can still be seen. The size given on the command line (a test) is not overridden. A window comes back
/// whole on the screen it was on, or whole in the middle of the main one when that screen is gone, and maximized if it was (`place_on_screens`).
fn saved_place(state: &State, persistent: bool, cx: &gpui_kit::App) -> Option<SavedPlace> {
    if !persistent || std::env::var_os("CURSIO_SIZE").is_some() {
        return None;
    }
    let window = state.window?;
    let (bounds, display) = place_on_screens(window, (560.0, 360.0), cx)?;
    // Only a Windows window is kept maximized (`Shell::note_window`): what a Mac's green button does is a place and a size like any other, and comes back as one.
    Some(SavedPlace { bounds, maximized: cfg!(windows) && window.maximized, display })
}

/// `window` put on the screens that there are now, against the work area of each one (what the menu bar, the Dock or the task bar leave), with the main one named: whole on the screen
/// it was on, whole in the middle of the main one when that screen is gone (`WindowState::placed`). The screen it is put on is given back, because the system is told it with the place:
/// a Mac counts a place from the corner of the screen it is to open on and opens it on the main screen where none is said, and Windows checks a place against the main screen alone
/// unless it is told which one the place is on. The Settings window is put by this as well, so that it comes back to the screen it was left on. A Windows place is kept and given back in the system's own
/// count, from the corner of the work area of the display, so the screens are counted so too: with a task bar at the top or at the left the window comes back to the very place it was kept at.
pub(crate) fn place_on_screens(window: config::WindowState, least: (f32, f32), cx: &gpui_kit::App) -> Option<(Bounds<gpui_kit::Pixels>, Option<gpui_kit::DisplayId>)> {
    // A screen that is asleep is missing from the list of the active ones; the main one is still there to be asked.
    let mut displays = cx.displays();
    if displays.is_empty() {
        displays.extend(cx.primary_display());
    }
    let main = cx
        .primary_display()
        .and_then(|main| displays.iter().position(|display| display.id() == main.id()))
        .unwrap_or(0);
    let screen_of = |area: Bounds<gpui_kit::Pixels>| (f32::from(area.origin.x), f32::from(area.origin.y), f32::from(area.size.width), f32::from(area.size.height));
    let areas: Vec<(config::Screen, config::Screen)> = displays.iter().map(|display| (screen_of(display.bounds()), screen_of(display.visible_bounds()))).collect();
    // The place of a Windows window is counted from the corner of the work area, not of the desktop (`config::placement_screens`).
    let screens = config::placement_screens(&areas, cfg!(windows));
    let (placed, on) = window.placed(&screens, main, least)?;
    Some((Bounds::new(point(px(placed.x), px(placed.y)), size(px(placed.width), px(placed.height))), displays.get(on).map(|display| display.id())))
}

/// A display as a window that is made new on it is worked out: what it has for windows, and how the system counts a place on it. Where a window stands (`Window::bounds`) and what a display has for windows
/// (`PlatformDisplay::visible_bounds`) are in the desktop's count, from the corner of the desktop. The place that a new window is asked for at is not, on Windows: it is the system's own, from the corner of what
/// the display leaves of itself (`config::placement_screens`), the count that a saved place is in (`place_on_screens`). With the task bar at the top or at the left of the display the two differ by the bar's thickness,
/// and a place that was worked out in the first and given in the second opens that far down and to the right, with its foot, its right edge and its buttons past the display. `Room` holds the room in the
/// system's count, and moves a place of the desktop's into it, so that what is worked out and what is asked for are in one. A Mac counts both alike, and so does a display with its task bar at the foot or at the right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Room {
    /// What the display has for windows, in the system's count: the screen that `place_on_screens` puts a saved place on.
    counted: Bounds<gpui_kit::Pixels>,
    /// How far the zero of that count is from the desktop's here, right and down (`config::placement_shift`).
    shift: (f32, f32),
}

impl Room {
    /// The room of a display that is `whole` and leaves `work` of itself for windows, both in the desktop's count; `windows` says whether the system counts a place as Windows does.
    pub(crate) fn new(whole: Bounds<gpui_kit::Pixels>, work: Bounds<gpui_kit::Pixels>, windows: bool) -> Room {
        let screen_of = |area: Bounds<gpui_kit::Pixels>| (f32::from(area.origin.x), f32::from(area.origin.y), f32::from(area.size.width), f32::from(area.size.height));
        let (whole, work) = (screen_of(whole), screen_of(work));
        let (x, y, wide, high) = config::placement_screens(&[(whole, work)], windows)[0];
        Room { counted: Bounds::new(point(px(x), px(y)), size(px(wide), px(high))), shift: config::placement_shift(whole, work, windows) }
    }

    /// The room of this display on this system.
    pub(crate) fn of(display: &dyn gpui_kit::PlatformDisplay) -> Room {
        Room::new(display.bounds(), display.visible_bounds(), cfg!(windows))
    }

    /// What the display has for windows, in the system's count: a place that is inside this is whole on the display.
    pub(crate) fn counted(&self) -> Bounds<gpui_kit::Pixels> {
        self.counted
    }

    /// A place in the desktop's count (where a window stands) in the system's, to be worked on beside `counted` and given to the system as it is.
    pub(crate) fn count(&self, desktop: Bounds<gpui_kit::Pixels>) -> Bounds<gpui_kit::Pixels> {
        Bounds::new(point(desktop.origin.x - px(self.shift.0), desktop.origin.y - px(self.shift.1)), desktop.size)
    }
}

/// The window's keys as Cursio gives them, with none of a person's changes: what a test that wants the keys binds.
#[cfg(test)]
pub(crate) fn bind_keys(cx: &mut gpui_kit::App) {
    bind_keys_with(cx, &config::KeysConfig::default());
}

/// The window's keys: the commands of the table (`keymap/table.rs`) with what the file changed in them, and the keys of a text field. The
/// component library's own keys are bound before this, and the bindings that come first are what the keymap counts as the library's.
pub(crate) fn bind_keys_with(cx: &mut gpui_kit::App, keys: &config::KeysConfig) {
    crate::keymap::live::remember(keys);
    // The first to see a press: a key that is held is told from a hand's second press before any other interceptor or binding hears it (`key_repeat.rs`).
    crate::key_repeat::install(cx);
    // The prefix and the key after it are heard before the keymap (`keymap/listen.rs`); a window with no prefix set pays one comparison a press.
    crate::keymap::listen::install(cx);
    // The keys that reach any window are counted for the diary that `Copy Recent Events` puts on the clipboard.
    crate::diary::install(cx);
    let mut bindings = crate::keymap::bindings(keys, cx);
    bindings.extend(field_keys());
    // The remark key is outside the table of keys on purpose: it is in no menu, palette or page, and only a trial window has it (`remark_ui::bindings`).
    bindings.extend(crate::remark_ui::bindings(cx));
    cx.bind_keys(bindings);
}

/// The window's keys bound again after the file changed them, while the app runs: the component library's keys stay, everything of Cursio's is taken
/// out and bound as the table and `keys` say, swapped and twinned as at the start, and the menu bar reads the new keys. The palette and the menus read
/// them through `keymap::live`, which `bind_keys_with` sets.
pub(crate) fn rebind_keys(cx: &mut gpui_kit::App, keys: &config::KeysConfig) {
    let library = layout_keys::library();
    let kept: Vec<gpui_kit::KeyBinding> = cx.key_bindings().borrow().bindings().take(library).cloned().collect();
    cx.clear_key_bindings();
    cx.bind_keys(kept);
    bind_keys_with(cx, keys);
    if swap_keys::on() {
        swap_keys::swap_bindings(cx, library);
    }
    layout_keys::rebind(cx);
    set_menus(cx);
}

/// The keyboard layout in use, for the page that records a key; none where the system cannot be asked (every test).
pub(crate) fn keyboard_layout(cx: &gpui_kit::App) -> Option<crate::keymap::layout::Layout> {
    layout_keys::in_use(cx)
}

/// The keys of a text field. The editor in it is the library's, and it binds
/// some keys that a single line has no use for: they are taken away from it,
/// so that they go to whoever holds the field (the arrows up and down are
/// the palette's list, Tab is its next row, ⌘F and ⌘[ are the window's); and
/// the ones a shell has taught are given back (⌃U, ⌃K, ⌃W delete, ⌃B and ⌃F
/// move, ⌃D and ⌃H delete a character). This is what runs after the
/// library's own keys are bound, which is what makes them win.
fn field_keys() -> Vec<KeyBinding> {
    field_keys_as(crate::keymap::windows::windows_keys())
}

/// `field_keys` for a window of a PC (`pc`) or not, so that a test says both. The editor's own keys that the window uses for itself are Command's on a Mac (`⌘]` and `⌘[` are
/// the panes', `⌘F` is Find) and are taken from it there. On a PC the editor's are Control's, and the window's are Control with Shift (`keymap/windows.rs`), so none of them is in
/// the way and none is taken (Control-F, the editor's search, is the shell's move to the right below); and the paste of the words as they are is `Ctrl+Shift+V`, which is what
/// a Windows program calls pasting as plain text. No key of a PC's is Command's, which is the Windows key.
fn field_keys_as(pc: bool) -> Vec<KeyBinding> {
    use gpui_kit::component::input::{
        Backspace, Copy as FieldCopy, Cut as FieldCut, Delete, DeleteToBeginningOfLine, DeleteToEndOfLine,
        DeleteToPreviousWordStart, Indent, IndentInline, MoveDown, MoveLeft, MovePageDown, MovePageUp, MoveRight,
        MoveUp, Outdent, OutdentInline, Paste as FieldPaste, Redo as FieldRedo, Replace, Search,
    };
    use gpui_kit::{Action, NoAction, Unbind};
    const IN: Option<&str> = Some("Input");
    const COMPOSER: Option<&str> = Some("Composer > Input");
    const OFFERING: Option<&str> = Some("Offering > Input");
    const PALETTE_FIELD: Option<&str> = Some("Palette > Input");
    let leave = |keys: &'static str, action: &dyn Action| KeyBinding::new(keys, Unbind(action.name().into()), IN);
    let mut all = vec![
        leave("up", &MoveUp),
        leave("down", &MoveDown),
        leave("pageup", &MovePageUp),
        leave("pagedown", &MovePageDown),
        leave("tab", &IndentInline),
        leave("shift-tab", &OutdentInline),
    ];
    if !pc {
        all.extend([leave("cmd-]", &Indent), leave("cmd-[", &Outdent), leave("cmd-f", &Search), leave("cmd-shift-f", &Replace)]);
    }
    if pc {
        // What a Windows program has in a text field beside the library's own keys (k6 of `build205_win_native_keys`): Control-Insert copies and Shift-Insert pastes, Shift-Delete cuts (the
        // library has it as Delete), and Control-Shift-Z is Redo as Control-Y is. The library has no key for a page selected with Shift or for the field's own menu: no action of it does either.
        all.extend([
            KeyBinding::new("ctrl-insert", FieldCopy, IN),
            KeyBinding::new("shift-insert", FieldPaste, IN),
            KeyBinding::new("shift-delete", FieldCut, IN),
            KeyBinding::new("ctrl-shift-z", FieldRedo, IN),
        ]);
    }
    all.extend([
        KeyBinding::new("ctrl-u", DeleteToBeginningOfLine, IN),
        KeyBinding::new("ctrl-k", DeleteToEndOfLine, IN),
        KeyBinding::new("ctrl-w", DeleteToPreviousWordStart, IN),
        KeyBinding::new("ctrl-d", Delete, IN),
        KeyBinding::new("ctrl-h", Backspace, IN),
        KeyBinding::new("ctrl-b", MoveLeft, IN),
        KeyBinding::new("ctrl-f", MoveRight, IN),
        // omp's own key for its history of prompts, in the Thread's field (an omp Thread only: another agent's field has no use for it).
        KeyBinding::new("ctrl-r", crate::actions::OpenPromptHistory, COMPOSER),
        // Cursor's key for the next mode (`cycleMode`): in the Thread's field Shift-Tab asks the agent for the mode that follows the one that is on (`chat_ui::key_steps`). Where the agent lists
        // none to step, or a permission waits for the keyboard, the handler lets the key go on, so that the keyboard goes back or to the card as it did.
        KeyBinding::new("shift-tab", crate::actions::CycleMode, COMPOSER),
        // Claude Code's own key for putting the draft aside (`chat:stash`), taken for the field of every Thread: Control-S puts the words aside in one slot, and the next message that is sent brings
        // them back (`chat_ui::draft_stash`). Where there is nothing to put aside or to bring back, or a command of the person's own is on the key where the keyboard is, the handler lets the key go on.
        // It is bound in the field only (`Composer > Input`), so a Terminal, an editor or a Browser pane never meets it, and it is the same key on a Mac and on a PC.
        KeyBinding::new("ctrl-s", crate::actions::StashDraft, COMPOSER),
        // Claude Code's own key for writing the prompt in an editor (`chat:externalEditor`): in the field of a Thread Control-G hands the words to the person's `$VISUAL` or `$EDITOR` and takes back
        // what it leaves (`chat_ui::view_editor`). Where the field is being used to change a queued message or a goal, the handler lets the key go on.
        KeyBinding::new("ctrl-g", crate::actions::EditDraft, COMPOSER),
        // Cursor's key for a paste of the words as they are. In the Thread's field and in the box that edits a message it is the paste that
        // a long text does not fold into a chip; a field that has no use for it takes no action, and the key does nothing there.
        KeyBinding::new(if pc { "ctrl-shift-v" } else { "cmd-shift-v" }, crate::actions::PasteAsText, IN),
        // The chat composer is the one editor with more than a line: in it
        // the arrows and the pages move between its lines again. The more
        // specific context and the later place win over the unbinding above.
        KeyBinding::new("up", MoveUp, COMPOSER),
        KeyBinding::new("down", MoveDown, COMPOSER),
        KeyBinding::new("pageup", MovePageUp, COMPOSER),
        KeyBinding::new("pagedown", MovePageDown, COMPOSER),
        // Control-P and Control-N are the line above and the line below in every Cocoa text field: where the field has lines they do what the arrows do,
        // and so among the rows that it offers (below). A field of one line has none to go to and does not take them, and a terminal keeps them for its shell.
        KeyBinding::new("ctrl-p", MoveUp, COMPOSER),
        KeyBinding::new("ctrl-n", MoveDown, COMPOSER),
        // While the composer offers commands or files, the arrows choose among them, Enter and Tab take the one that is
        // chosen, and Escape lets them go: they are the offers' and not the editor's. Later than the ones above, which
        // are as deep, so that they win.
        KeyBinding::new("up", OfferUp, OFFERING),
        KeyBinding::new("down", OfferDown, OFFERING),
        KeyBinding::new("ctrl-p", OfferUp, OFFERING),
        KeyBinding::new("ctrl-n", OfferDown, OFFERING),
        KeyBinding::new("enter", OfferAccept, OFFERING),
        KeyBinding::new("tab", OfferAccept, OFFERING),
        KeyBinding::new("escape", OfferClose, OFFERING),
        // Control-J and Control-K are the rows below and above in the palette's lists, as Control-N and Control-P are (b4151): the palette takes them from the key that its field gets (`Palette::key_down`).
        // The field has Control-K as the delete to the end of the line (above), and the window's keymap may give either key another job, so that the key never got to the palette. In the palette's
        // field, as deep as the library's keys and bound later, the two keys do nothing of their own and let the keyboard go on to the palette.
        KeyBinding::new("ctrl-j", NoAction, PALETTE_FIELD),
        KeyBinding::new("ctrl-k", NoAction, PALETTE_FIELD),
    ]);
    // The lines that wait for their turn, with the keyboard among them: a context of their own, which no field has (`app/queue_keys.rs`).
    all.extend(queue_keys::queue_keys_as(pc));
    all
}

thread_local! {
    /// Whether the Cursio menu's `Secure Keyboard Entry` shows its check: the key `secure_keyboard_entry` as the window last read it. A menu's
    /// checks are fixed when `set_menus` runs, so the menu is built again when this changes (`show_secure_keyboard_entry_checked`).
    static SECURE_MENU_CHECK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Whether the View menu's full screen line says `Exit Full Screen`: the window that changed it last fills the screen. The words of a menu are fixed when `set_menus`
    /// runs, so the menu is built again when this changes (`show_full_screen`).
    static FULL_SCREEN_MENU: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// What the View menu's submenus tick, as a window last said it (`show_view_ticks`): nothing until one has.
    static VIEW_TICKS: std::cell::Cell<Option<ViewTicks>> = const { std::cell::Cell::new(None) };
}

/// The check of the Cursio menu's `Secure Keyboard Entry` follows the key: the menus are built again only when it is another than it was.
pub(crate) fn show_secure_keyboard_entry_checked(on: bool, cx: &mut gpui_kit::App) {
    if SECURE_MENU_CHECK.replace(on) != on {
        set_menus(cx);
    }
}

/// What the View menu's full screen line says for a window that fills the screen (`on`) or does not: where a press goes. The palette's row says the same in sentence
/// case (`Command::ToggleFullScreen`).
pub(crate) fn full_screen_words(on: bool) -> &'static str {
    if on { tr!("Exit Full Screen") } else { tr!("Enter Full Screen") }
}

/// The View menu's full screen line follows the window: the menus are built again only when it is another than it was (`Workspace::note_full_screen` says it).
pub(crate) fn show_full_screen(on: bool, cx: &mut gpui_kit::App) {
    if FULL_SCREEN_MENU.replace(on) != on {
        set_menus(cx);
    }
}

/// What the View menu's submenus tick: where the tabs stand, the colour scheme that is kept, the style of the pane heads and the interface style. A menu's checks are fixed when
/// `set_menus` runs, so the menus are built again when one of these changes (`Workspace::note_view_ticks` says it, from the frame, whatever door changed it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ViewTicks {
    pub place: config::TabsPlace,
    pub scheme: &'static str,
    pub pane_style: config::PaneStyle,
    pub interface_style: config::InterfaceStyle,
}

/// The ticks of the View menu's submenus follow the window: the menus are built again only when they are others than they were. With two windows in two states it shows the
/// one that changed last, as the full screen line does.
pub(crate) fn show_view_ticks(ticks: ViewTicks, cx: &mut gpui_kit::App) {
    if VIEW_TICKS.replace(Some(ticks)) != Some(ticks) {
        set_menus(cx);
    }
}

/// The View menu's submenus, one for each choice that Customize View has (b3181): a line for each way, with a tick on the one in force as the window last said it
/// (`show_view_ticks`; none is ticked until a window has). The places of the tabs are the four words of Settings, Appearance, `Tab position`; the schemes are the picker's.
/// A pane's head has no row for when it shows (Always, On hover, Hidden) and the theme has none for tinting, so there is no submenu for either.
fn view_choices() -> Vec<MenuItem> {
    let ticks = VIEW_TICKS.get();
    let tabs = [
        (tr!("Top"), config::TabsPlace::Top),
        (tr!("Bottom"), config::TabsPlace::Bottom),
        (tr!("Left"), config::TabsPlace::Left),
        (tr!("Right"), config::TabsPlace::Right),
    ];
    let panes = [(tr!("Comfortable"), config::PaneStyle::Comfortable), (tr!("Compact"), config::PaneStyle::Compact)];
    let looks = [(tr!("Glass"), config::InterfaceStyle::Glass), (tr!("Classic"), config::InterfaceStyle::Classic)];
    vec![
        MenuItem::submenu(Menu::new(tr!("Color Scheme")).items(
            theme::schemes::all().iter().map(|scheme| MenuItem::action(scheme.name, PickScheme(scheme.id.to_string())).checked(ticks.is_some_and(|ticks| ticks.scheme == scheme.id))),
        )),
        MenuItem::submenu(Menu::new(tr!("Tabs")).items(tabs.into_iter().map(|(name, place)| MenuItem::action(name, PlaceTabs(place)).checked(ticks.is_some_and(|ticks| ticks.place == place))))),
        MenuItem::submenu(Menu::new(tr!("Pane Style")).items(panes.into_iter().map(|(name, style)| MenuItem::action(name, StylePanes(style)).checked(ticks.is_some_and(|ticks| ticks.pane_style == style))))),
        MenuItem::submenu(Menu::new(tr!("Interface Style")).items(looks.into_iter().map(|(name, style)| MenuItem::action(name, StyleInterface(style)).checked(ticks.is_some_and(|ticks| ticks.interface_style == style))))),
    ]
}

pub(crate) fn set_menus(cx: &mut gpui_kit::App) {
    let began = std::time::Instant::now();
    set_menus_now(cx);
    // Every call is said, with how long it took: the menu bar is built again whenever a check in it changes, and a start that builds it twice shows it.
    crate::start_log::note("menus_set", began.elapsed().as_millis());
}

fn set_menus_now(cx: &mut gpui_kit::App) {
    cx.set_menus(vec![
        Menu::new(tr!("Cursio")).items([
            MenuItem::action(tr!("About Cursio"), About),
            MenuItem::action(tr!("Check for Updates…"), CheckForUpdates),
            MenuItem::separator(),
            // Customize stands over Settings, so that Secure Keyboard Entry stays right under the Settings it belongs to.
            MenuItem::action(tr!("Customize Agents…"), OpenCustomize),
            MenuItem::action(tr!("Settings…"), OpenSettings),
            MenuItem::action(tr!("Secure Keyboard Entry"), ToggleSecureKeyboardEntry).checked(SECURE_MENU_CHECK.get()),
            MenuItem::separator(),
            MenuItem::os_submenu(tr!("Services"), SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action(tr!("Hide Cursio"), Hide),
            MenuItem::action(tr!("Hide Others"), HideOthers),
            MenuItem::action(tr!("Show All"), ShowAll),
            MenuItem::separator(),
            MenuItem::action(tr!("Quit Cursio"), Quit),
            MenuItem::action(tr!("Quit and End All Panes"), QuitAndEndSessions),
        ]),
        Menu::new(tr!("Shell")).items([
            MenuItem::action(tr!("New Tab"), NewTab),
            MenuItem::action(tr!("New Thread"), NewThread),
            MenuItem::action(tr!("New Terminal"), NewTerminal),
            MenuItem::action(tr!("New Thread on Computer…"), NewThreadOnComputer),
            MenuItem::action(tr!("Split Right"), SplitRight),
            MenuItem::action(tr!("Split Down"), SplitDown),
            MenuItem::action(tr!("Split Best Fit"), SplitBestFit),
            MenuItem::action(tr!("Split Left"), SplitLeft),
            MenuItem::action(tr!("Split Up"), SplitUp),
            MenuItem::action(tr!("Zoom Pane"), ZoomPane),
            // The pane that has the keyboard leaves the split and floats over it (b5152, Rex Beta's pane lines); the key is its row's.
            MenuItem::action(tr!("Float Pane"), PopOutPane),
            // The arrows of the pane that has the keyboard, each a submenu of the four sides: the keys are rows of the key table, and the palette has a row for each of the twelve (b5152).
            MenuItem::submenu(Menu::new(tr!("Focus Pane")).items([
                MenuItem::action(tr!("On the Left"), FocusPaneLeft),
                MenuItem::action(tr!("On the Right"), FocusPaneRight),
                MenuItem::action(tr!("Above"), FocusPaneUp),
                MenuItem::action(tr!("Below"), FocusPaneDown),
            ])),
            MenuItem::submenu(Menu::new(tr!("Resize Pane")).items([
                MenuItem::action(tr!("To the Left"), ResizePaneLeft),
                MenuItem::action(tr!("To the Right"), ResizePaneRight),
                MenuItem::action(tr!("Upward"), ResizePaneUp),
                MenuItem::action(tr!("Downward"), ResizePaneDown),
            ])),
            MenuItem::submenu(Menu::new(tr!("Move Pane")).items([
                MenuItem::action(tr!("To the Left"), MovePaneLeft),
                MenuItem::action(tr!("To the Right"), MovePaneRight),
                MenuItem::action(tr!("Upward"), MovePaneUp),
                MenuItem::action(tr!("Downward"), MovePaneDown),
            ])),
            MenuItem::separator(),
            MenuItem::action(tr!("Close Pane"), ClosePane),
            // Close other panes has no row of its own in the key table (the palette made one, with no key until a person gives it one): the line asks for that row, and shows the key that row has.
            MenuItem::action(tr!("Close Other Panes"), RunCommand(crate::palette::Command::CloseOtherPanes)),
            MenuItem::action(tr!("Close Tab"), CloseTab),
            MenuItem::action(tr!("Close Window"), CloseWindow),
            MenuItem::action(tr!("Reopen Closed Tab"), ReopenClosedTab),
            MenuItem::separator(),
            MenuItem::action(tr!("Rename Tab…"), RenameTab),
            MenuItem::action(tr!("Pin Tab"), PinTab),
            MenuItem::action(tr!("Move Tab Left"), MoveTabLeft),
            MenuItem::action(tr!("Move Tab Right"), MoveTabRight),
            MenuItem::action(tr!("Move Tab Up"), MoveTabUp),
            MenuItem::action(tr!("Move Tab Down"), MoveTabDown),
        ]),
        Menu::new(tr!("Edit")).items([
            MenuItem::os_action(tr!("Undo"), gpui_kit::component::input::Undo, OsAction::Undo),
            MenuItem::os_action(tr!("Redo"), gpui_kit::component::input::Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action(tr!("Cut"), gpui_kit::component::input::Cut, OsAction::Cut),
            MenuItem::os_action(tr!("Copy"), gpui_kit::component::input::Copy, OsAction::Copy),
            MenuItem::os_action(tr!("Paste"), gpui_kit::component::input::Paste, OsAction::Paste),
            MenuItem::os_action(tr!("Select All"), gpui_kit::component::input::SelectAll, OsAction::SelectAll),
            MenuItem::separator(),
            MenuItem::action(tr!("Ask Agent"), AskAgent),
            // Dim while the Thread in front has nothing to stop: the window hears this action only then (`workspace/stop_door.rs`).
            MenuItem::action(tr!("Stop the Agent"), StopAgent),
            MenuItem::separator(),
            MenuItem::action(tr!("Find…"), OpenFind),
            MenuItem::action(tr!("Find Next"), FindNext),
            MenuItem::action(tr!("Find Previous"), FindPrevious),
            MenuItem::action(tr!("Search in Files…"), SearchInFiles),
            MenuItem::separator(),
            MenuItem::action(tr!("Command History…"), OpenHistory),
            MenuItem::action(tr!("Clear Screen"), ClearScreen),
        ]),
        Menu::new(tr!("View")).items(
            [
                MenuItem::action(tr!("Command Palette"), TogglePalette),
                MenuItem::action(tr!("Show the Board"), ShowAllTabs),
                MenuItem::action(tr!("Show or Hide Sessions"), ToggleSessions),
                MenuItem::action(tr!("Show or Hide Files"), ToggleFiles),
                MenuItem::action(tr!("Show or Hide Tab List"), ToggleTabList),
                MenuItem::action(tr!("Customize View…"), CustomizeView),
                MenuItem::separator(),
            ]
            .into_iter()
            .chain(view_choices())
            .chain([
                MenuItem::separator(),
                MenuItem::action(tr!("Find a File…"), FindFile),
                MenuItem::action(tr!("Go to a Project…"), OpenProjects),
                MenuItem::action(tr!("Go to a Tab…"), OpenTabs),
                MenuItem::action(tr!("Go to a Session…"), OpenSessions),
                MenuItem::action(tr!("Notices"), OpenNotices),
                MenuItem::action(tr!("Show Thread Pictures"), OpenGallery),
                MenuItem::separator(),
                MenuItem::action(tr!("Text Size: Bigger"), IncreaseFontSize),
                MenuItem::action(tr!("Text Size: Smaller"), DecreaseFontSize),
                MenuItem::action(tr!("Text Size: Actual"), ResetFontSize),
                MenuItem::action(tr!("Interface Size: Bigger"), IncreaseUiScale),
                MenuItem::action(tr!("Interface Size: Smaller"), DecreaseUiScale),
                MenuItem::action(tr!("Interface Size: Actual"), ResetUiScale),
                MenuItem::separator(),
                MenuItem::action(tr!("Equalize Panes"), EqualizePanes),
                MenuItem::action(tr!("Light or Dark"), ToggleAppearance),
                MenuItem::separator(),
                MenuItem::action(full_screen_words(FULL_SCREEN_MENU.get()), ToggleFullScreen),
            ]),
        ),
        Menu::new(tr!("Window")).items([
            MenuItem::action(tr!("Minimize"), Minimize),
            MenuItem::action(tr!("Zoom"), Zoom),
            MenuItem::separator(),
            MenuItem::action(tr!("Back"), GoBack),
            MenuItem::action(tr!("Forward"), GoForward),
            MenuItem::action(tr!("Next Area"), FocusNextArea),
            MenuItem::action(tr!("Previous Area"), FocusPreviousArea),
            MenuItem::action(tr!("Next Tab"), NextTab),
            MenuItem::action(tr!("Previous Tab"), PreviousTab),
            MenuItem::action(tr!("Next Pane"), FocusNextPane),
            MenuItem::action(tr!("Previous Pane"), FocusPreviousPane),
            MenuItem::action(tr!("Go to Recent Pane"), GoToRecentPane),
            MenuItem::action(tr!("Go to Recent Pane in Tab"), GoToRecentPaneInTab),
            MenuItem::action(tr!("Focus Back in Window"), FocusBackInWindow),
            MenuItem::action(tr!("Focus Back in Tab"), FocusBackInTab),
            MenuItem::action(tr!("Next Waiting Pane in This Window"), NextAttention),
            MenuItem::separator(),
            MenuItem::action(tr!("Next Computer"), NextMachine),
            MenuItem::action(tr!("Previous Computer"), PreviousMachine),
        ]),
        Menu::new(tr!("Help")).items([
            MenuItem::action(tr!("Set Up Agents…"), OpenWelcome),
            MenuItem::action(tr!("Cursio Guide"), OpenGuide),
            MenuItem::action(tr!("Open Settings File"), OpenConfigFile),
            MenuItem::action(tr!("Release Notes"), ReleaseNotes),
            MenuItem::action(tr!("Copy Version Info"), CopyVersionInfo),
            MenuItem::action(tr!("Copy Recent Events"), CopyDiagnostics),
        ]),
    ]);
}

/// What `CURSIO_FONT_SIZE` says: a size within the range the config holds it in. `nan` parses as a number and `clamp` hands a NaN on as it
/// is; the config refuses it (`FontConfig::settle`: every cell would be one pixel wide) and the environment is applied after the config,
/// so it must not bring it back: it is no size, as `abc` is none.
fn font_size_of(text: &str) -> Option<f32> {
    text.parse::<f32>().ok().filter(|size| !size.is_nan()).map(|size| size.clamp(6.0, 72.0))
}

/// Two numbers that an environment variable says as `x,y`. `nan` and `inf` parse as numbers and are none here: a window that is put at
/// them, or sized to them, reaches the system as it is.
fn pair_of(text: &str) -> Option<(f32, f32)> {
    let (a, b) = text.split_once(',')?;
    let (a, b): (f32, f32) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
    (a.is_finite() && b.is_finite()).then_some((a, b))
}

/// The size that `CURSIO_SIZE` says, no bigger than the biggest real screen (`config::WINDOW_MOST`, as the file's size is). It has no floor,
/// as the file's has: the scripts run windows of 410 by 500 and 200 by 300 on purpose.
fn window_size_of(text: &str) -> Option<(f32, f32)> {
    let (width, height) = pair_of(text)?;
    Some((width.min(config::WINDOW_MOST.0), height.min(config::WINDOW_MOST.1)))
}

fn env_pair(name: &str) -> Option<(f32, f32)> {
    pair_of(&std::env::var(name).ok()?)
}

mod layout_keys;

mod queue_keys;

#[cfg(test)]
mod display_room_tests;
#[cfg(test)]
mod env_tests;

#[cfg(all(test, feature = "offscreen"))]
mod layout_keys_tests;

#[cfg(all(test, feature = "offscreen"))]
mod win_layout_keys_tests;

// The presses that Windows calls text (AltGr, the dead keys) through a window that has a place for text in its focus, and the chord of Alt with a dead key that the window runs itself (`keymap/alt_text.rs`); for Windows.
#[cfg(all(test, feature = "offscreen"))]
mod win_text_presses_tests;

#[cfg(all(test, feature = "offscreen"))]
mod menu_doors_tests;

// Where a window that was saved is opened again: its own place, and a place off every screen put whole in the middle of the main one.
#[cfg(all(test, feature = "offscreen"))]
mod place_restart_tests;

#[cfg(all(test, feature = "offscreen"))]
mod keys_edit_tests;

// `Explain a shortcut`: what the app's keymap would do with a press where the keyboard is, said as a dry run (`keymap::explain`).
#[cfg(all(test, feature = "offscreen"))]
mod key_explain_tests;

#[cfg(all(test, feature = "offscreen"))]
mod prefix_tests;
// Control-S is the key of the field of a Thread and no other place's: a pane with a program in it, a field of a page and the Files panel hear it as they did.
#[cfg(all(test, feature = "offscreen"))]
mod stash_key_tests;
#[cfg(all(test, feature = "offscreen"))]
mod taps_tests;

#[cfg(all(test, feature = "offscreen"))]
mod bind_keys_tests;

// Every line of the Mac's menu has a row in the palette, or is named with why it has none (`build177_win_keys_fonts_and_look`, t4).
#[cfg(all(test, feature = "offscreen"))]
mod menu_rows_tests;

// The Help menu has a line for the guide, as Rex Beta's has one for its help.
#[cfg(all(test, feature = "offscreen"))]
mod help_guide_tests;

// The Help menu has a line that copies the diagnostics (b2577).
#[cfg(all(test, feature = "offscreen"))]
mod diagnostics_menu_tests;

#[cfg(all(test, feature = "offscreen"))]
mod sequence_tests;

#[cfg(all(test, feature = "offscreen"))]
mod mode_tests;

// A window that could not reach its session server says so (`build288_restart_tells_the_truth`).
#[cfg(all(test, feature = "offscreen"))]
mod no_server_tests;

#[cfg(all(test, feature = "offscreen"))]
mod field_ctrl_pn_tests;

// The View menu's submenus of choices and the ticks that follow the window (b3181).
#[cfg(all(test, feature = "offscreen"))]
mod view_choices_tests;
// The Edit menu's line that stops the agent (`StopAgent`): one line after Ask Agent, in no other menu, and no row of the table of keys runs it.
#[cfg(all(test, feature = "offscreen"))]
mod stop_agent_menu_tests;
// The second chords of five commands (b3527 to b3531) in the keymap itself.
#[cfg(all(test, feature = "offscreen"))]
mod second_chords_keys_tests;
// The laws of the keys over the keymap itself: one action to a chord in a context, every bound action a row or a field's, and the four Cyrillic layouts of the study.
#[cfg(all(test, feature = "offscreen"))]
mod key_laws_tests;

#[cfg(all(test, feature = "offscreen"))]
mod tests {
    use super::*;
    use crate::chat::Event;
    use crate::chat_ui::ChatView;
    use crate::probe::lock_window;
    use crate::quick_entry_ui::{QuickEntryView, QuickEvent};
    use crate::settings_ui::{SettingsEvent, SettingsView};
    use crate::terminal::Terminal;
    use crate::theme::Theme;
    use crate::welcome_ui::{WelcomeEvent, WelcomeView};
    use crate::wire::PaneInfo;
    use crate::testkit::wire::pane_info_for_test;
    use gpui_kit::{Action, Context, Entity, InteractiveElement as _, OwnedMenuItem, ParentElement as _, Render, Styled as _, TestAppContext, Window, div};
    use std::cell::Cell;
    use std::rc::Rc;

    fn menu_action(cx: &TestAppContext, menu_name: &str, item_name: &str) -> Box<dyn Action> {
        let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
        let menu = menus
            .iter()
            .find(|menu| menu.name.as_ref() == menu_name)
            .unwrap_or_else(|| panic!("missing menu {menu_name}"));
        menu.items
            .iter()
            .find_map(|item| match item {
                OwnedMenuItem::Action { name, action, .. } if name.as_str() == item_name => {
                    Some(action.boxed_clone())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing item {item_name} in {menu_name}"))
    }

    #[gpui_kit::test]
    fn edit_menu_copy_paste_and_select_all_work_in_the_thread_composer(cx: &mut TestAppContext) {
        let _guard = lock_window();
        let session = Session::connect(false).expect("a server inside the test");
        let info = PaneInfo { process: "cursio".into(), ..pane_info_for_test(41) };
        let theme = Theme::new(Appearance::Dark);
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
            set_menus(cx);
            let terminal = cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx));
            session.unregister(info.id);
            terminal.update(cx, |terminal, cx| {
                terminal.hears(
                    &[
                        Event::Reset,
                        Event::Hello {
                            who: "Claude".into(),
                            cwd: "/w".into(),
                            ready: true,
                            session: Some("s1".into()),
                        },
                    ],
                    cx,
                );
            });
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| {
                    let mut view = ChatView::new(terminal, theme, "Menlo".into(), true, window, cx);
                    view.draft_task = None;
                    view.composer.update(cx, |input, cx| {
                        input.set_value("hello from composer", window, cx);
                        input.focus(window, cx);
                    });
                    view
                })
            })
            .expect("a window")
        });

        let select_all = menu_action(cx, "Edit", "Select All");
        let copy = menu_action(cx, "Edit", "Copy");
        let paste = menu_action(cx, "Edit", "Paste");

        cx.update_window(handle, |_, window, cx| {
            let _ = window.draw(cx);
            assert!(window.is_action_available(select_all.as_ref(), cx));
            assert!(window.is_action_available(copy.as_ref(), cx));
            assert!(window.is_action_available(paste.as_ref(), cx));

            window.dispatch_action(select_all, cx);
            window.dispatch_action(copy, cx);
        })
        .unwrap();

        assert_eq!(
            cx.read(|cx| cx.read_from_clipboard().and_then(|item| item.text())),
            Some("hello from composer".into())
        );

        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.composer.update(cx, |input, cx| input.set_value("", window, cx));
                assert_eq!(view.draft(cx), "");
            });
            window.dispatch_action(paste, cx);
        })
        .unwrap();

        assert_eq!(cx.read(|cx| view.read(cx).draft(cx)), "hello from composer");
    }

    #[gpui_kit::test]
    fn edit_menu_undo_redo_and_cut_work_in_the_thread_composer(cx: &mut TestAppContext) {
        let _guard = lock_window();
        let session = Session::connect(false).expect("a server inside the test");
        let info = PaneInfo { process: "cursio".into(), ..pane_info_for_test(42) };
        let theme = Theme::new(Appearance::Dark);
        let (handle, view) = cx.update(|cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
            set_menus(cx);
            let terminal = cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx));
            session.unregister(info.id);
            terminal.update(cx, |terminal, cx| {
                terminal.hears(
                    &[
                        Event::Reset,
                        Event::Hello {
                            who: "Claude".into(),
                            cwd: "/w".into(),
                            ready: true,
                            session: Some("s1".into()),
                        },
                    ],
                    cx,
                );
            });
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| {
                    let mut view = ChatView::new(terminal, theme, "Menlo".into(), true, window, cx);
                    view.draft_task = None;
                    view.composer.update(cx, |input, cx| {
                        input.insert("draft to cut", window, cx);
                        input.focus(window, cx);
                    });
                    view
                })
            })
            .expect("a window")
        });

        let select_all = menu_action(cx, "Edit", "Select All");
        let cut = menu_action(cx, "Edit", "Cut");
        let undo = menu_action(cx, "Edit", "Undo");
        let redo = menu_action(cx, "Edit", "Redo");

        cx.update_window(handle, |_, window, cx| {
            let _ = window.draw(cx);
            assert!(window.is_action_available(cut.as_ref(), cx));
            assert!(window.is_action_available(undo.as_ref(), cx));
            assert!(window.is_action_available(redo.as_ref(), cx));

            window.dispatch_action(select_all, cx);
            window.dispatch_action(cut, cx);
        })
        .unwrap();

        assert_eq!(cx.read(|cx| view.read(cx).draft(cx)), "");
        assert_eq!(
            cx.read(|cx| cx.read_from_clipboard().and_then(|item| item.text())),
            Some("draft to cut".into())
        );

        cx.update_window(handle, |_, window, cx| {
            window.dispatch_action(undo, cx);
        })
        .unwrap();
        assert_eq!(cx.read(|cx| view.read(cx).draft(cx)), "draft to cut");

        cx.update_window(handle, |_, window, cx| {
            window.dispatch_action(redo, cx);
        })
        .unwrap();
        assert_eq!(cx.read(|cx| view.read(cx).draft(cx)), "");
    }

    struct SheetHost {
        settings: Option<Entity<SettingsView>>,
        welcome: Option<Entity<WelcomeView>>,
        minimized: Rc<Cell<usize>>,
        zoomed: Rc<Cell<usize>>,
    }

    impl Render for SheetHost {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            let minimized = self.minimized.clone();
            let zoomed = self.zoomed.clone();
            div()
                .size_full()
                .relative()
                .on_action(move |_: &Minimize, _, _| {
                    minimized.set(minimized.get() + 1);
                })
                .on_action(move |_: &Zoom, _, _| {
                    zoomed.set(zoomed.get() + 1);
                })
                .on_action(cx.listener(|this, _: &ClosePane, _, cx| {
                    if this.welcome.is_some() {
                        this.welcome = None;
                        cx.notify();
                    } else if this.settings.is_some() {
                        this.settings = None;
                        cx.notify();
                    }
                }))
                .children(self.settings.clone())
                .children(self.welcome.clone())
        }
    }

    #[gpui_kit::test]
    fn cmd_w_and_window_actions_work_while_settings_welcome_or_quick_entry_is_open(cx: &mut TestAppContext) {
        let _guard = lock_window();
        let config = Config::default();
        let theme = Theme::new(Appearance::Dark);
        let minimized = Rc::new(Cell::new(0));
        let zoomed = Rc::new(Cell::new(0));
        let min_clone = minimized.clone();
        let zoom_clone = zoomed.clone();

        let (handle, host) = cx.update(|cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
            set_menus(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
                let settings = cx.new(|cx| SettingsView::new(&config, theme, ThemeChoice::Auto, window, cx));
                cx.new(|cx| {
                    cx.subscribe(&settings, |this: &mut SheetHost, _, event: &SettingsEvent, cx| {
                        if matches!(event, SettingsEvent::Close) {
                            this.settings = None;
                            cx.notify();
                        }
                    })
                    .detach();
                    SheetHost {
                        settings: Some(settings),
                        welcome: None,
                        minimized: min_clone,
                        zoomed: zoom_clone,
                    }
                })
            })
            .expect("a window")
        });

        let minimize = menu_action(cx, "Window", "Minimize");
        let zoom = menu_action(cx, "Window", "Zoom");
        let close_pane = menu_action(cx, "Shell", "Close Pane");

        cx.update_window(handle, |_, window, cx| {
            let _ = window.draw(cx);
            assert!(window.is_action_available(minimize.as_ref(), cx));
            assert!(window.is_action_available(zoom.as_ref(), cx));
            assert!(window.is_action_available(close_pane.as_ref(), cx));
            // Mended to a deliberate change (his A1148c: Settings is a window of its own): the sheet answers Minimize and Zoom itself, with the window's own calls, and GPUI's test window has
            // none of them (`unimplemented!()`), so the two are dispatched below, with Welcome open, where the host counts them; the sheet is only asked to close here.
            window.dispatch_action(close_pane.boxed_clone(), cx);
        })
        .unwrap();

        assert!(cx.read(|cx| host.read(cx).settings.is_none()), "ClosePane closes Settings");

        // Open Welcome and verify Minimize, Zoom, and ClosePane work there too.
        cx.update_window(handle, |_, window, cx| {
            let welcome = cx.new(|cx| WelcomeView::new(theme, Default::default(), window, cx));
            host.update(cx, |host, cx| {
                cx.subscribe(&welcome, |this: &mut SheetHost, _, event: &WelcomeEvent, cx| {
                    if matches!(event, WelcomeEvent::Done) {
                        this.welcome = None;
                        cx.notify();
                    }
                })
                .detach();
                host.welcome = Some(welcome);
                cx.notify();
            });
            let _ = window.draw(cx);
            assert!(window.is_action_available(minimize.as_ref(), cx));
            assert!(window.is_action_available(zoom.as_ref(), cx));
            assert!(window.is_action_available(close_pane.as_ref(), cx));
            window.dispatch_action(minimize.boxed_clone(), cx);
            window.dispatch_action(zoom.boxed_clone(), cx);
            window.dispatch_action(close_pane.boxed_clone(), cx);
        })
        .unwrap();

        assert_eq!((minimized.get(), zoomed.get()), (1, 1), "Minimize and Zoom reach the window's handlers while Welcome is open");
        assert!(cx.read(|cx| host.read(cx).welcome.is_none()), "ClosePane closes Welcome");

        // Open QuickEntryView in a window and verify ClosePane emits QuickEvent::Close.
        let closed_quick = Rc::new(Cell::new(false));
        let closed_quick_clone = closed_quick.clone();
        let (q_handle, _q_view) = cx.update(|cx| {
            gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
                let view = cx.new(|cx| QuickEntryView::new(theme, true, window, cx));
                cx.subscribe(&view, move |_, event: &QuickEvent, _| {
                    if matches!(event, QuickEvent::Close { .. }) {
                        closed_quick_clone.set(true);
                    }
                })
                .detach();
                view
            })
            .expect("quick entry window")
        });

        cx.update_window(q_handle, |_, window, cx| {
            let _ = window.draw(cx);
            assert!(window.is_action_available(close_pane.as_ref(), cx));
            window.dispatch_action(close_pane, cx);
        })
        .unwrap();

        assert!(closed_quick.get(), "ClosePane dismisses QuickEntry");
    }

    #[test]
    fn left_room_gives_the_left_edge_back_in_full_screen_and_keeps_78pt_for_traffic_lights_at_80_percent() {
        use crate::workspace::{BAR_LEFT, left_room_for};
        // The fact of a Mac's window, whatever this build is for: a Windows window keeps no room (`a_windows_window_keeps_no_room_for_the_traffic_lights_it_does_not_have`).
        let left_room = |fullscreen, scale| left_room_for(false, fullscreen, scale);
        assert_eq!(left_room(true, 1.0), crate::controls::LG);
        assert_eq!(left_room(true, 0.8), crate::controls::LG);
        assert_eq!(left_room(false, 1.0), BAR_LEFT);
        assert!((left_room(false, 0.8) * 0.8) >= 78.0, "at 80% scale real left padding must be >= 78pt");
        assert!((left_room(false, 0.9) * 0.9) >= 78.0, "at 90% scale real left padding must be >= 78pt");
        assert_eq!(left_room(false, 1.2), BAR_LEFT);
    }

    #[test]
    fn a_windows_window_keeps_no_room_for_the_traffic_lights_it_does_not_have() {
        use crate::workspace::{BAR_LEFT, left_room_for};
        // `build199_win_one_row_native`: the bar is the caption and its three buttons stand at the right end, so what the bar draws starts a margin of 12 points from the left
        // edge, in a window and in full screen, at any scale; a Mac's 88 would be a hole at the left of a Windows bar (the owner's «выглядит как-то ужасно»).
        for (fullscreen, scale) in [(false, 1.0), (false, 0.8), (false, 1.5), (true, 1.0), (true, 0.8)] {
            assert_eq!(left_room_for(true, fullscreen, scale), 12.0, "fullscreen {fullscreen}, scale {scale}");
        }
        const { assert!(BAR_LEFT > 12.0, "and it is the Mac that keeps the room") };
    }

    #[test]
    fn the_windows_buttons_have_their_middle_on_the_middle_of_the_bar_and_of_the_one_row_by_the_size_the_system_draws_them() {
        use crate::sidebar::reveal::LightsSize;
        use crate::workspace::{BAR_HEIGHT, lights_fit};
        // Mended to the new fact by fix422 (rule 8): the pin said "six points above the middle" (`LIGHTS_ABOVE_MIDDLE` 6.0, measured by the owner's A611 on a Retina picture: with 5.0 the three
        // circles stood one point low), which holds only for a button 12 across. This Mac's system draws them 14 across, so the six is half of the button's size and no constant any more: the top
        // is the middle less half of it. `chrome_pill_tests` pins both ways (room before and after, the middle of the circles) for both sizes.
        // The window's first placing (`run`) asks `lights_fit` for the bar's middle, and the move to one row (`put_the_lights`) for the row's own: one rule.
        for (diameter, pitch, above) in [(12.0, 20.0, 6.0), (14.0, 23.0, 7.0)] {
            let size = LightsSize::square(diameter, pitch);
            assert_eq!(lights_fit(BAR_HEIGHT / 2.0, size).1, BAR_HEIGHT / 2.0 - above, "the bar's lights, {diameter} across");
            assert_eq!(lights_fit(30.0, size).1, 30.0 - above, "the lights of a row whose middle is lower stand as much lower, {diameter} across");
        }
    }

    #[gpui_kit::test]
    fn ctrl_cmd_space_is_bound_to_show_character_palette_in_terminal(cx: &mut TestAppContext) {
        let _guard = lock_window();
        let session = Session::connect(false).expect("a server inside the test");
        let info = pane_info_for_test(43);
        let theme = Theme::new(Appearance::Dark);
        let (handle, _view) = cx.update(|cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
            set_menus(cx);
            let terminal = cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx));
            session.unregister(info.id);
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                cx.new(|cx| {
                    let view = crate::view::TerminalView::new(terminal, theme, gpui_kit::px(13.0), window, cx);
                    window.focus(&view.focus, cx);
                    view
                })
            })
            .expect("a window")
        });

        cx.update_window(handle, |_, window, cx| {
            let _ = window.draw(cx);
            let action = gpui_kit::component::input::ShowCharacterPalette;
            assert!(
                window.is_action_available(&action, cx),
                "ShowCharacterPalette must be handled on TerminalView"
            );
            let mut ctx = gpui_kit::KeyContext::default();
            ctx.add("Terminal");
            let bindings = window.bindings_for_action_in_context(&action, ctx);
            assert!(
                bindings.iter().any(|binding| binding.keystrokes().len() == 1
                    && binding.keystrokes()[0].key() == "space"
                    && binding.keystrokes()[0].modifiers().control
                    && binding.keystrokes()[0].modifiers().platform),
                "ctrl-cmd-space must be bound to ShowCharacterPalette in Terminal"
            );
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn shell_and_view_menus_offer_new_thread_all_tabs_sessions_and_tab_list(cx: &mut TestAppContext) {
        let _guard = lock_window();
        cx.update(|cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
            set_menus(cx);
        });

        let new_thread = menu_action(cx, "Shell", "New Thread");
        assert!(new_thread.partial_eq(&NewThread));
        assert!(menu_action(cx, "View", "Show the Board").partial_eq(&ShowAllTabs));
        assert!(menu_action(cx, "View", "Show or Hide Sessions").partial_eq(&ToggleSessions));
        assert!(menu_action(cx, "View", "Show or Hide Tab List").partial_eq(&ToggleTabList));
        assert!(menu_action(cx, "View", "Notices").partial_eq(&OpenNotices), "the list of what the foot line, the agents and the commands told");
    }

    #[gpui_kit::test]
    fn cursio_and_help_menus_follow_macos_layout_with_services_and_hide(cx: &mut TestAppContext) {
        let _guard = lock_window();
        cx.update(|cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
            set_menus(cx);
        });

        let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
        let cursio = menus.iter().find(|menu| menu.name.as_ref() == "Cursio").expect("Cursio menu");
        let cursio_labels: Vec<String> = cursio
            .items
            .iter()
            .map(|item| match item {
                OwnedMenuItem::Separator => "---".to_string(),
                OwnedMenuItem::Action { name, .. } => name.clone(),
                OwnedMenuItem::SystemMenu(os_menu) => {
                    assert!(os_menu.menu_type == SystemMenuType::Services);
                    format!("system:{}", os_menu.name)
                }
                OwnedMenuItem::Submenu(menu) => format!("sub:{}", menu.name),
            })
            .collect();
        assert_eq!(
            cursio_labels,
            vec![
                "About Cursio",
                "Check for Updates…",
                "---",
                // MENDED to the new fact (build172, C6): the door to Customize is a line of this menu, over Settings.
                "Customize Agents…",
                "Settings…",
                "Secure Keyboard Entry",
                "---",
                "system:Services",
                "---",
                "Hide Cursio",
                "Hide Others",
                "Show All",
                "---",
                "Quit Cursio",
                "Quit and End All Panes",
            ]
        );
        assert!(menu_action(cx, "Cursio", "Hide Cursio").partial_eq(&Hide));
        assert!(menu_action(cx, "Cursio", "Hide Others").partial_eq(&HideOthers));
        assert!(menu_action(cx, "Cursio", "Show All").partial_eq(&ShowAll));
        assert!(menu_action(cx, "Cursio", "Check for Updates…").partial_eq(&CheckForUpdates), "the look for a newer Cursio, under About, as a Mac app has it");
        assert!(menu_action(cx, "Cursio", "Customize Agents…").partial_eq(&OpenCustomize), "the one place for what the agents can use");
        assert!(menu_action(cx, "Help", "Set Up Agents…").partial_eq(&OpenWelcome));
        assert!(menu_action(cx, "Help", "Cursio Guide").partial_eq(&OpenGuide), "the guide that the palette opens with `Open the guide`");
        assert!(menu_action(cx, "Help", "Open Settings File").partial_eq(&OpenConfigFile));
        assert!(menu_action(cx, "Help", "Release Notes").partial_eq(&ReleaseNotes), "the Help menu has the page of the version that runs");
        assert!(menu_action(cx, "Help", "Copy Version Info").partial_eq(&CopyVersionInfo), "and the line that says which build this is, to paste into an issue");
    }

    /// The check beside `Secure Keyboard Entry` in the Cursio menu, as the installed menus say it.
    fn secure_item_checked(cx: &TestAppContext) -> bool {
        let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
        let cursio = menus.iter().find(|menu| menu.name.as_ref() == "Cursio").expect("Cursio menu");
        cursio
            .items
            .iter()
            .find_map(|item| match item {
                OwnedMenuItem::Action { name, checked, .. } if name.as_str() == "Secure Keyboard Entry" => Some(*checked),
                _ => None,
            })
            .expect("the item is in the Cursio menu")
    }

    #[gpui_kit::test]
    fn the_cursio_menu_has_secure_keyboard_entry_after_settings_and_its_check_follows_the_key(cx: &mut TestAppContext) {
        let _guard = lock_window();
        cx.update(|cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
            set_menus(cx);
        });
        let menus = cx.read(|cx| cx.get_menus()).expect("menus installed");
        let cursio = menus.iter().find(|menu| menu.name.as_ref() == "Cursio").expect("Cursio menu");
        let names: Vec<&str> = cursio
            .items
            .iter()
            .filter_map(|item| match item {
                OwnedMenuItem::Action { name, .. } => Some(name.as_str()),
                _ => None,
            })
            .collect();
        let settings = names.iter().position(|name| *name == "Settings…").expect("Settings…");
        assert_eq!(names.get(settings + 1), Some(&"Secure Keyboard Entry"), "right after Settings…: {names:?}");
        assert!(menu_action(cx, "Cursio", "Secure Keyboard Entry").partial_eq(&ToggleSecureKeyboardEntry));
        assert!(!secure_item_checked(cx), "the key is off unless the file says it is on: no check");
        cx.update(|cx| show_secure_keyboard_entry_checked(true, cx));
        assert!(secure_item_checked(cx), "the key is on: the item is checked");
        cx.update(|cx| show_secure_keyboard_entry_checked(true, cx));
        assert!(secure_item_checked(cx), "the same word again changes nothing");
        cx.update(|cx| show_secure_keyboard_entry_checked(false, cx));
        assert!(!secure_item_checked(cx), "and off again");
    }

    #[test]
    fn window_title_includes_project_and_tab_with_truncation() {
        use crate::workspace::window_title;
        let cases: &[(Option<&str>, Option<&str>, &str)] = &[
            (None, None, "Cursio"),
            (Some(""), Some("  "), "Cursio"),
            (Some("cursio"), None, "Cursio · cursio"),
            (None, Some("zsh"), "Cursio · zsh"),
            (Some("cursio"), Some("cursio"), "Cursio · cursio"),
            (Some("cursio"), Some("Claude"), "Cursio · cursio · Claude"),
            (
                Some("very-long-project-folder-name-that-goes-past-thirty-six"),
                Some("fix the window title in mission control and dock menu"),
                "Cursio · very-long-project-folder-name-that-… · fix the window title in mission con…",
            ),
        ];
        for &(project, tab, expected) in cases {
            assert_eq!(window_title(project, tab), expected, "for ({project:?}, {tab:?})");
        }
    }
}
