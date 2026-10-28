//! The window: opening it, its keys and its menus, and handing it to GPUI.

use crate::actions::*;
use crate::config::{self, Config, State, ThemeChoice};
#[cfg(target_os = "macos")]
use crate::macos;
use crate::session::Session;
use crate::shell::Shell;
use crate::theme::{self, Appearance};
use crate::{access, assets, controls, harness, rail_ui, summon, swap_keys, widgets};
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

/// The config as the file says it now, with what the environment says over it.
pub(crate) fn reloaded_config() -> Config {
    let (mut config, problem) = Config::load();
    if let Some(problem) = problem {
        eprintln!("cursio: {problem}");
    }
    apply_environment(&mut config);
    config
}

pub fn run() {
    crate::logging::init();
    // The looks that came from other terminals (`cursio import`) are read before anything is dressed in one.
    for problem in theme::custom::reload(&crate::import::schemes_dir()) {
        eprintln!("cursio: a look that came from another terminal: {problem}");
    }
    let config = reloaded_config();

    // A scripted run is a test: it must not touch the user's sessions, take
    // the keyboard, or leave anything behind.
    let scripted = std::env::var_os("CURSIO_SCRIPT").is_some();
    let persistent = match std::env::var("CURSIO_PERSIST").as_deref() {
        Ok("1") => true,
        Ok("0") => false,
        _ => !scripted,
    };
    let session = match Session::connect(persistent) {
        Ok(session) => session,
        Err(error) => {
            eprintln!(
                "cursio: the session server is not available ({error}); \
                 programs will end with this window"
            );
            Session::connect(false).expect("a server inside the window")
        }
    };
    let state = if session.persistent() {
        State::load()
    } else {
        State::default()
    };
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

    let application = harness::application(scripted).with_assets(assets::Assets);
    // The Dock icon was clicked while the window was away.
    application.on_reopen(|_| summon::send(summon::Command::Show));
    // A folder was dropped on the Dock icon, or given to the app by Finder or by `open -a Cursio FOLDER`: it is queued for the window,
    // which opens it as `cursio PATH` does (`open_paths.rs`).
    application.on_open_urls(|urls| crate::open_paths::hand_over_urls(&urls));
    application.run(move |cx| {
        gpui_kit::init(cx);
        // What the system says of contrast and transparency is read now, once; the file's word for motion is taken (`access.rs`).
        access::start(config.reduce_motion);
        // What the system says of motion has been read into the app by now.
        widgets::follow_the_system(cx);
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
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_action(|_: &Hide, cx| cx.hide());
        cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
        cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
        cx.on_action(|_: &OpenConfigFile, _| {
            if let Err(error) = crate::config::open_settings() {
                eprintln!("cursio: cannot open the settings: {error}");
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
        bind_keys(cx);
        if swap_keys::on() {
            swap_keys::swap_bindings(cx, library_keys);
        }
        // The twins of the chords that the layout in use cannot type as written (the French `&` for `cmd-1`, the `}` that Shift and `]` make), after the
        // swap: they are written for it, and bound again each time the keyboard layout changes (`app/layout_keys.rs`).
        layout_keys::follow(cx, library_keys);
        set_menus(cx);
        cx.on_window_closed(|cx, _| {
            // The rail's windows are not what keeps Cursio going.
            if cx.windows().iter().all(|window| rail_ui::is_panel(window.window_id())) {
                cx.quit();
            }
        })
        .detach();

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
            .scheme(system);
        let glass = access::glass_on(config.glass);
        let look = theme::Theme::from_scheme(scheme);
        theme::apply_component_theme(&if glass { look.glassy() } else { look }, cx);
        controls::tune(cx);
        theme::sync_scrollbar_motion(cx);

        let window_size = (config.window.width, config.window.height);
        let bounds = match env_pair("CURSIO_POS") {
            Some((x, y)) => Bounds::new(
                point(px(x), px(y)),
                size(px(window_size.0), px(window_size.1)),
            ),
            None => saved_bounds(&state, session.persistent(), cx)
                .unwrap_or_else(|| Bounds::centered(None, size(px(window_size.0), px(window_size.1)), cx)),
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Cursio".into()),
                appears_transparent: true,
                // The lights keep their place in the bar: their top is 5 px above its middle (18 in the 46 px bar it
                // was), so it follows the bar's height.
                traffic_light_position: Some(point(px(18.0), px(crate::workspace::BAR_HEIGHT / 2.0 - 5.0))),
            }),
            focus: !scripted,
            show: true,
            kind: WindowKind::Normal,
            window_background: if glass {
                WindowBackgroundAppearance::Blurred
            } else {
                WindowBackgroundAppearance::Transparent
            },
            window_min_size: Some(size(px(560.0), px(360.0))),
            app_id: Some("cursio".into()),
            app_owns_titlebar_drag: true,
            ..Default::default()
        };

        let opened = theme::open_window(options, cx, |window, cx| {
            #[cfg(target_os = "macos")]
            macos::prepare_window(window, scheme.family, look.tint);
            let shell =
                cx.new(|cx| Shell::new(scheme, config, session, state, scripted, window, cx));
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
        let (window, shell) = match opened {
            Ok(opened) => opened,
            Err(error) => {
                eprintln!("cursio: could not open a window: {error:#}");
                cx.quit();
                return;
            }
        };
        if !scripted {
            cx.activate(true);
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
                Err(error) => eprintln!("cursio: `cursio rail status` cannot be answered: {error}"),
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
        // A notification was pressed, on its body or on one of its buttons: the shell does what that asks (`Shell::banner_pressed`). This is
        // the one handler there is (a second registration replaces the first), so it is told once, here, and not for each banner.
        cx.on_system_notification_response({
            let shell = shell.clone();
            move |response, cx| {
                let _ = window.update(cx, |_, window, cx| {
                    shell.update(cx, |shell, cx| shell.banner_pressed(&response.tag, response.action_id.as_deref(), window, cx))
                });
            }
        });

        if let Ok(path) = std::env::var("CURSIO_SCRIPT") {
            harness::run(path, shell, window, cx);
        }
    });
}

/// Where the window was last time, if that place can still be seen. The
/// size given on the command line (a test) is not overridden.
fn saved_bounds(state: &State, persistent: bool, cx: &gpui_kit::App) -> Option<Bounds<gpui_kit::Pixels>> {
    if !persistent || std::env::var_os("CURSIO_SIZE").is_some() {
        return None;
    }
    // A screen that is asleep is missing from the list of the active ones;
    // the main one is still there to be asked.
    let mut areas: Vec<_> = cx.displays().iter().map(|display| display.bounds()).collect();
    if areas.is_empty() {
        areas.extend(cx.primary_display().map(|display| display.bounds()));
    }
    let screens: Vec<config::Screen> = areas
        .iter()
        .map(|area| {
            (
                f32::from(area.origin.x),
                f32::from(area.origin.y),
                f32::from(area.size.width),
                f32::from(area.size.height),
            )
        })
        .collect();
    let fitted = state.window?.fitted(&screens, (560.0, 360.0))?;
    Some(Bounds::new(
        point(px(fitted.x), px(fitted.y)),
        size(px(fitted.width), px(fitted.height)),
    ))
}

pub(crate) fn bind_keys(cx: &mut gpui_kit::App) {
    let mut bindings = vec![
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-alt-q", QuitAndEndSessions, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("cmd-alt-h", HideOthers, None),
        // Inside a terminal.
        KeyBinding::new("cmd-c", CopySelection, Some("Terminal")),
        KeyBinding::new("cmd-v", PasteClipboard, Some("Terminal")),
        KeyBinding::new("cmd-a", SelectAllText, Some("Terminal")),
        KeyBinding::new("cmd-k", ClearScreen, Some("Terminal")),
        // Between the prompts of a shell that says where they are (iTerm2's keys for its marks). Where there are none
        // the keys go on to the program.
        KeyBinding::new("cmd-up", PreviousPrompt, Some("Terminal")),
        KeyBinding::new("cmd-down", NextPrompt, Some("Terminal")),
        KeyBinding::new("cmd-shift-up", SelectLastOutput, Some("Terminal")),
        KeyBinding::new("cmd-shift-c", CopyLastOutput, Some("Terminal")),
        // The output of the block under the pointer (of the last command, when the pointer is on none).
        KeyBinding::new("cmd-shift-down", SelectBlockOutput, Some("Terminal")),
        // The window root binds Tab/Shift-Tab to focus navigation; a terminal
        // needs them as plain keys.
        KeyBinding::new("tab", gpui_kit::NoAction, Some("Terminal")),
        KeyBinding::new("shift-tab", gpui_kit::NoAction, Some("Terminal")),
        KeyBinding::new(
            "ctrl-cmd-space",
            gpui_kit::component::input::ShowCharacterPalette,
            Some("Terminal"),
        ),
        // Tabs and panes.
        KeyBinding::new("cmd-t", NewTab, Some("Workspace")),
        KeyBinding::new("cmd-alt-n", NewThread, Some("Workspace")),
        // A plain shell, whatever `new_tab` says that New Tab opens (the order of 2026-10-27 asked for Shift-Command-T, which Reopen Closed Tab
        // has held since the browser's own key was taken: Option and Command is its pair with New Thread's Option and Command and N).
        KeyBinding::new("cmd-alt-t", NewTerminal, Some("Workspace")),
        KeyBinding::new("cmd-w", ClosePane, Some("Workspace")),
        KeyBinding::new("cmd-w", ClosePane, Some("Settings")),
        KeyBinding::new("cmd-w", ClosePane, Some("Welcome")),
        KeyBinding::new("cmd-w", ClosePane, Some("Import")),
        KeyBinding::new("cmd-w", ClosePane, Some("QuickEntry")),
        KeyBinding::new("cmd-shift-w", CloseTab, Some("Workspace")),
        // What a browser has: the tab that was closed last comes back; and a tab is pinned to the start of the row.
        KeyBinding::new("cmd-shift-t", ReopenClosedTab, Some("Workspace")),
        KeyBinding::new("cmd-alt-p", PinTab, Some("Workspace")),
        KeyBinding::new("cmd-d", SplitRight, Some("Workspace")),
        KeyBinding::new("cmd-shift-d", SplitDown, Some("Workspace")),
        KeyBinding::new("cmd-shift-]", NextTab, Some("Workspace")),
        KeyBinding::new("cmd-shift-[", PreviousTab, Some("Workspace")),
        // What a browser has for all its tabs at once.
        KeyBinding::new("cmd-shift-\\", ShowAllTabs, Some("Workspace")),
        KeyBinding::new("ctrl-tab", NextTab, Some("Workspace")),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, Some("Workspace")),
        KeyBinding::new("cmd-]", FocusNextPane, Some("Workspace")),
        KeyBinding::new("cmd-[", FocusPreviousPane, Some("Workspace")),
        KeyBinding::new("cmd-alt-left", FocusPaneLeft, Some("Workspace")),
        KeyBinding::new("cmd-alt-right", FocusPaneRight, Some("Workspace")),
        KeyBinding::new("cmd-alt-up", FocusPaneUp, Some("Workspace")),
        KeyBinding::new("cmd-alt-down", FocusPaneDown, Some("Workspace")),
        KeyBinding::new("cmd-ctrl-=", EqualizePanes, Some("Workspace")),
        // Park the pane with the keyboard, and fan the parked ones (Tern's keys): the cards of the hand are walked by the arrows.
        // Rename Tab had a menu line and no key (Tern: the same Shift-Cmd-R, which is free here).
        KeyBinding::new("cmd-shift-r", RenameTab, Some("Workspace")),
        KeyBinding::new("ctrl-shift-down", ParkPane, Some("Workspace")),
        KeyBinding::new("ctrl-shift-up", ParkedPanes, Some("Workspace")),
        // Tern's keys for moving a tab: the same two, which are free here.
        KeyBinding::new("ctrl-shift-,", MoveTabLeft, Some("Workspace")),
        KeyBinding::new("ctrl-shift-.", MoveTabRight, Some("Workspace")),
        // The divider of the pane with the keyboard a step the way of the arrow, and the pane itself against its neighbour (`pane_keys.rs`).
        KeyBinding::new("cmd-ctrl-left", ResizePaneLeft, Some("Workspace")),
        KeyBinding::new("cmd-ctrl-right", ResizePaneRight, Some("Workspace")),
        KeyBinding::new("cmd-ctrl-up", ResizePaneUp, Some("Workspace")),
        KeyBinding::new("cmd-ctrl-down", ResizePaneDown, Some("Workspace")),
        KeyBinding::new("cmd-alt-shift-left", MovePaneLeft, Some("Workspace")),
        KeyBinding::new("cmd-alt-shift-right", MovePaneRight, Some("Workspace")),
        KeyBinding::new("cmd-alt-shift-up", MovePaneUp, Some("Workspace")),
        KeyBinding::new("cmd-alt-shift-down", MovePaneDown, Some("Workspace")),
        // GPUI names the Return key "enter"; the task's "cmd-shift-return" is this one.
        KeyBinding::new("cmd-shift-enter", ZoomPane, Some("Workspace")),
        KeyBinding::new("cmd-j", NextAttention, Some("Workspace")),
        KeyBinding::new("cmd-ctrl-]", NextMachine, Some("Workspace")),
        KeyBinding::new("cmd-ctrl-[", PreviousMachine, Some("Workspace")),
        // Looks.
        KeyBinding::new("cmd-=", IncreaseFontSize, Some("Workspace")),
        KeyBinding::new("cmd-+", IncreaseFontSize, Some("Workspace")),
        KeyBinding::new("cmd--", DecreaseFontSize, Some("Workspace")),
        KeyBinding::new("cmd-0", ResetFontSize, Some("Workspace")),
        // The same three with Option are the interface's size: Command alone is the text of the panes.
        KeyBinding::new("cmd-alt-=", IncreaseUiScale, Some("Workspace")),
        KeyBinding::new("cmd-alt-+", IncreaseUiScale, Some("Workspace")),
        KeyBinding::new("cmd-alt--", DecreaseUiScale, Some("Workspace")),
        KeyBinding::new("cmd-alt-0", ResetUiScale, Some("Workspace")),
        KeyBinding::new("cmd-shift-l", ToggleAppearance, Some("Workspace")),
        KeyBinding::new("cmd-m", Minimize, None),
        KeyBinding::new("cmd-shift-p", TogglePalette, Some("Workspace")),
        KeyBinding::new("cmd-p", TogglePalette, Some("Workspace")),
        KeyBinding::new("cmd-k", TogglePalette, Some("Chat")),
        KeyBinding::new("cmd-k", TogglePalette, Some("Palette")),
        // Quote the words that the bar over a selection of a Thread holds: bound in the context that the Thread has while a bar is up and in no
        // other, so that with no bar the key is the field's and the terminal's as it was.
        KeyBinding::new("cmd-l", crate::chat_ui::QuoteSelection, Some(crate::chat_ui::BAR_CONTEXT)),
        KeyBinding::new("cmd-,", OpenSettings, Some("Workspace")),
        KeyBinding::new("cmd-f", OpenFind, Some("Workspace")),
        KeyBinding::new("cmd-g", FindNext, Some("Workspace")),
        KeyBinding::new("cmd-shift-g", FindPrevious, Some("Workspace")),
        KeyBinding::new("cmd-r", OpenHistory, Some("Workspace")),
        KeyBinding::new("cmd-b", ToggleFiles, Some("Workspace")),
        KeyBinding::new("cmd-shift-b", FindFile, Some("Workspace")),
        KeyBinding::new("cmd-o", OpenProjects, Some("Workspace")),
        KeyBinding::new("cmd-shift-o", OpenTabs, Some("Workspace")),
        KeyBinding::new("cmd-shift-s", OpenSessions, Some("Workspace")),
        KeyBinding::new("cmd-shift-a", AskAgent, Some("Workspace")),
        // One key for each of the three panels (`⌥⌘` + first letter: S for Sessions, F for Files, C for Changes):
        // if closed, opens the panel and puts the keyboard in it; if open, puts the keyboard in it. `⌘B` stays
        // the toggle for the Files panel (`ToggleFiles`), and `⌥⌘S/F/C` are free in `Workspace`, `Terminal`, and `Input`.
        KeyBinding::new("cmd-alt-s", FocusSessions, Some("Workspace")),
        KeyBinding::new("cmd-alt-f", FocusFiles, Some("Workspace")),
        KeyBinding::new("cmd-alt-c", FocusChanges, Some("Workspace")),
        KeyBinding::new("shift-f10", ContextMenu, Some("Workspace")),
        KeyBinding::new("menu", ContextMenu, Some("Workspace")),
        // Picture in picture (Tern's key): the pane pops out of the split as a float, and the same key puts a float back.
        KeyBinding::new("cmd-ctrl-p", PopOutPane, Some("Workspace")),
        KeyBinding::new("cmd-;", AskOnTheSide, Some("Workspace")),
        // The walk of a review: `⌥⌘V` opens the next file of the Changes list that is not viewed (V for viewed, beside C for Changes).
        KeyBinding::new("cmd-alt-v", NextUnviewed, Some("Workspace")),
    ];
    for number in 1..=9 {
        bindings.push(KeyBinding::new(
            &format!("cmd-{number}"),
            SelectTab(number - 1),
            Some("Workspace"),
        ));
    }
    // With the palette open the keys belong to it: shortcuts that would
    // change the window behind it do nothing, and tab moves in its list.
    for keys in [
        "cmd-t", "cmd-w", "cmd-shift-w", "cmd-d", "cmd-shift-d", "cmd-shift-]", "cmd-shift-[",
        "ctrl-tab", "ctrl-shift-tab", "cmd-]", "cmd-[", "cmd-alt-left", "cmd-alt-right",
        "cmd-alt-up", "cmd-alt-down", "cmd-ctrl-=", "cmd-ctrl-]", "cmd-ctrl-[", "cmd-=", "cmd-+",
        "cmd--", "cmd-0", "cmd-alt-=", "cmd-alt-+", "cmd-alt--", "cmd-alt-0",
        "cmd-shift-l", "cmd-,", "tab", "shift-tab", "cmd-1", "cmd-2", "cmd-3", "cmd-4", "cmd-5",
        "cmd-6", "cmd-7", "cmd-8", "cmd-9", "cmd-f", "cmd-g", "cmd-shift-g", "cmd-b", "cmd-shift-b",
        "cmd-shift-a", "cmd-shift-\\", "cmd-shift-t", "cmd-alt-t", "cmd-alt-p", "cmd-shift-enter",
        "cmd-alt-s", "cmd-alt-f", "cmd-alt-c", "shift-f10", "menu", "cmd-;", "cmd-alt-v",
        "cmd-ctrl-left", "cmd-ctrl-right", "cmd-ctrl-up", "cmd-ctrl-down", "ctrl-shift-down", "ctrl-shift-up", "cmd-shift-r", "ctrl-shift-,", "ctrl-shift-.",
        "cmd-alt-shift-left", "cmd-alt-shift-right", "cmd-alt-shift-up", "cmd-alt-shift-down", "cmd-ctrl-p",
    ] {
        bindings.push(KeyBinding::new(keys, gpui_kit::NoAction, Some("Palette")));
    }
    // The quick-entry bar keeps Tab for its list of targets: the window root would move the focus off the field with it.
    for keys in ["tab", "shift-tab"] {
        bindings.push(KeyBinding::new(keys, gpui_kit::NoAction, Some("QuickEntry")));
    }
    // A chat with a permission waiting keeps Tab for it: it brings the keyboard into the card and walks its buttons (`ask_dock.rs`).
    for keys in ["tab", "shift-tab"] {
        bindings.push(KeyBinding::new(keys, gpui_kit::NoAction, Some("Permit")));
    }
    // The open Usage card keeps Tab: nothing in it is a stop, and the root would take the keyboard out of it to the stops behind its scrim,
    // and the card goes with the keyboard (`workspace/card/usage_card.rs`).
    for keys in ["tab", "shift-tab"] {
        bindings.push(KeyBinding::new(keys, gpui_kit::NoAction, Some("UsageCard")));
    }
    // The picker over a Thread (omp's sessions and models) keeps Tab for the other view of its list; the root would take the keyboard out of
    // its search with it (`chat_ui/omp_sheets/view.rs`).
    for keys in ["tab", "shift-tab"] {
        bindings.push(KeyBinding::new(keys, gpui_kit::NoAction, Some("PickerSheet")));
    }
    // The card of a side keeps Tab for its two stops, the field and the close button: the root would take the keyboard out of the card to the
    // stops behind it (`chat_ui/side`).
    for keys in ["tab", "shift-tab"] {
        bindings.push(KeyBinding::new(keys, gpui_kit::NoAction, Some("SideCard")));
    }
    bindings.extend(field_keys());
    cx.bind_keys(bindings);
}

/// The keys of a text field. The editor in it is the library's, and it binds
/// some keys that a single line has no use for: they are taken away from it,
/// so that they go to whoever holds the field (the arrows up and down are
/// the palette's list, Tab is its next row, ⌘F and ⌘[ are the window's); and
/// the ones a shell has taught are given back (⌃U, ⌃K, ⌃W delete, ⌃B and ⌃F
/// move, ⌃D and ⌃H delete a character). This is what runs after the
/// library's own keys are bound, which is what makes them win.
fn field_keys() -> Vec<KeyBinding> {
    use gpui_kit::component::input::{
        Backspace, Delete, DeleteToBeginningOfLine, DeleteToEndOfLine, DeleteToPreviousWordStart, Indent,
        IndentInline, MoveDown, MoveLeft, MovePageDown, MovePageUp, MoveRight, MoveUp, Outdent, OutdentInline,
        Replace, Search,
    };
    use gpui_kit::{Action, Unbind};
    const IN: Option<&str> = Some("Input");
    const COMPOSER: Option<&str> = Some("Composer > Input");
    const OFFERING: Option<&str> = Some("Offering > Input");
    let leave = |keys: &str, action: &dyn Action| KeyBinding::new(keys, Unbind(action.name().into()), IN);
    vec![
        leave("up", &MoveUp),
        leave("down", &MoveDown),
        leave("pageup", &MovePageUp),
        leave("pagedown", &MovePageDown),
        leave("tab", &IndentInline),
        leave("shift-tab", &OutdentInline),
        leave("cmd-]", &Indent),
        leave("cmd-[", &Outdent),
        leave("cmd-f", &Search),
        leave("cmd-shift-f", &Replace),
        KeyBinding::new("ctrl-u", DeleteToBeginningOfLine, IN),
        KeyBinding::new("ctrl-k", DeleteToEndOfLine, IN),
        KeyBinding::new("ctrl-w", DeleteToPreviousWordStart, IN),
        KeyBinding::new("ctrl-d", Delete, IN),
        KeyBinding::new("ctrl-h", Backspace, IN),
        KeyBinding::new("ctrl-b", MoveLeft, IN),
        KeyBinding::new("ctrl-f", MoveRight, IN),
        // omp's own key for its history of prompts, in the Thread's field (an omp Thread only: another agent's field has no use for it).
        KeyBinding::new("ctrl-r", crate::actions::OpenPromptHistory, COMPOSER),
        // Cursor's key for a paste of the words as they are. In the Thread's field and in the box that edits a message it is the paste that
        // a long text does not fold into a chip; a field that has no use for it takes no action, and the key does nothing there.
        KeyBinding::new("cmd-shift-v", crate::actions::PasteAsText, IN),
        // The chat composer is the one editor with more than a line: in it
        // the arrows and the pages move between its lines again. The more
        // specific context and the later place win over the unbinding above.
        KeyBinding::new("up", MoveUp, COMPOSER),
        KeyBinding::new("down", MoveDown, COMPOSER),
        KeyBinding::new("pageup", MovePageUp, COMPOSER),
        KeyBinding::new("pagedown", MovePageDown, COMPOSER),
        // While the composer offers commands or files, the arrows choose among them, Enter and Tab take the one that is
        // chosen, and Escape lets them go: they are the offers' and not the editor's. Later than the ones above, which
        // are as deep, so that they win.
        KeyBinding::new("up", OfferUp, OFFERING),
        KeyBinding::new("down", OfferDown, OFFERING),
        KeyBinding::new("enter", OfferAccept, OFFERING),
        KeyBinding::new("tab", OfferAccept, OFFERING),
        KeyBinding::new("escape", OfferClose, OFFERING),
    ]
}

thread_local! {
    /// Whether the Cursio menu's `Secure Keyboard Entry` shows its check: the key `secure_keyboard_entry` as the window last read it. A menu's
    /// checks are fixed when `set_menus` runs, so the menu is built again when this changes (`show_secure_keyboard_entry_checked`).
    static SECURE_MENU_CHECK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The check of the Cursio menu's `Secure Keyboard Entry` follows the key: the menus are built again only when it is another than it was.
pub(crate) fn show_secure_keyboard_entry_checked(on: bool, cx: &mut gpui_kit::App) {
    if SECURE_MENU_CHECK.replace(on) != on {
        set_menus(cx);
    }
}

pub(crate) fn set_menus(cx: &mut gpui_kit::App) {
    cx.set_menus(vec![
        Menu::new("Cursio").items([
            MenuItem::action("About Cursio", About),
            MenuItem::separator(),
            MenuItem::action("Settings…", OpenSettings),
            MenuItem::action("Secure Keyboard Entry", ToggleSecureKeyboardEntry).checked(SECURE_MENU_CHECK.get()),
            MenuItem::separator(),
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action("Hide Cursio", Hide),
            MenuItem::action("Hide Others", HideOthers),
            MenuItem::action("Show All", ShowAll),
            MenuItem::separator(),
            MenuItem::action("Quit Cursio", Quit),
            MenuItem::action("Quit and End All Panes", QuitAndEndSessions),
        ]),
        Menu::new("Shell").items([
            MenuItem::action("New Tab", NewTab),
            MenuItem::action("New Thread", NewThread),
            MenuItem::action("New Terminal", NewTerminal),
            MenuItem::action("Split Right", SplitRight),
            MenuItem::action("Split Down", SplitDown),
            MenuItem::action("Zoom Pane", ZoomPane),
            MenuItem::separator(),
            MenuItem::action("Close Pane", ClosePane),
            MenuItem::action("Close Tab", CloseTab),
            MenuItem::action("Reopen Closed Tab", ReopenClosedTab),
            MenuItem::separator(),
            MenuItem::action("Rename Tab…", RenameTab),
            MenuItem::action("Pin Tab", PinTab),
            MenuItem::action("Move Tab Left", MoveTabLeft),
            MenuItem::action("Move Tab Right", MoveTabRight),
        ]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", gpui_kit::component::input::Undo, OsAction::Undo),
            MenuItem::os_action("Redo", gpui_kit::component::input::Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", gpui_kit::component::input::Cut, OsAction::Cut),
            MenuItem::os_action("Copy", gpui_kit::component::input::Copy, OsAction::Copy),
            MenuItem::os_action("Paste", gpui_kit::component::input::Paste, OsAction::Paste),
            MenuItem::os_action("Select All", gpui_kit::component::input::SelectAll, OsAction::SelectAll),
            MenuItem::separator(),
            MenuItem::action("Ask Agent", AskAgent),
            MenuItem::separator(),
            MenuItem::action("Find…", OpenFind),
            MenuItem::action("Find Next", FindNext),
            MenuItem::action("Find Previous", FindPrevious),
            MenuItem::separator(),
            MenuItem::action("Command History…", OpenHistory),
            MenuItem::action("Clear Screen", ClearScreen),
        ]),
        Menu::new("View").items([
            MenuItem::action("Command Palette", TogglePalette),
            MenuItem::action("Show All Tabs", ShowAllTabs),
            MenuItem::action("Show or Hide Sessions", ToggleSessions),
            MenuItem::action("Show or Hide Files", ToggleFiles),
            MenuItem::action("Vertical or Horizontal Tabs", ToggleTabLayout),
            MenuItem::action("Find a File…", FindFile),
            MenuItem::action("Go to a Project…", OpenProjects),
            MenuItem::action("Go to a Tab…", OpenTabs),
            MenuItem::action("Go to a Session…", OpenSessions),
            MenuItem::separator(),
            MenuItem::action("Bigger", IncreaseFontSize),
            MenuItem::action("Smaller", DecreaseFontSize),
            MenuItem::action("Actual Size", ResetFontSize),
            MenuItem::action("Interface Bigger", IncreaseUiScale),
            MenuItem::action("Interface Smaller", DecreaseUiScale),
            MenuItem::action("Interface Actual Size", ResetUiScale),
            MenuItem::separator(),
            MenuItem::action("Equalize Panes", EqualizePanes),
            MenuItem::action("Light or Dark", ToggleAppearance),
        ]),
        Menu::new("Window").items([
            MenuItem::action("Minimize", Minimize),
            MenuItem::action("Zoom", Zoom),
            MenuItem::separator(),
            MenuItem::action("Next Tab", NextTab),
            MenuItem::action("Previous Tab", PreviousTab),
            MenuItem::action("Next Pane", FocusNextPane),
            MenuItem::action("Previous Pane", FocusPreviousPane),
            MenuItem::action("Next Pane That Needs You", NextAttention),
            MenuItem::separator(),
            MenuItem::action("Next Computer", NextMachine),
            MenuItem::action("Previous Computer", PreviousMachine),
        ]),
        Menu::new("Help").items([
            MenuItem::action("Welcome and Setup…", OpenWelcome),
            MenuItem::action("Open Config File", OpenConfigFile),
            MenuItem::action("Release Notes", ReleaseNotes),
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

#[cfg(test)]
mod env_tests;

#[cfg(all(test, feature = "offscreen"))]
mod layout_keys_tests;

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
    use crate::wire::{PaneInfo, pane_info_for_test};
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
            window.dispatch_action(minimize.boxed_clone(), cx);
            window.dispatch_action(zoom.boxed_clone(), cx);
            window.dispatch_action(close_pane.boxed_clone(), cx);
        })
        .unwrap();

        assert_eq!(minimized.get(), 1);
        assert_eq!(zoomed.get(), 1);
        assert!(cx.read(|cx| host.read(cx).settings.is_none()), "ClosePane closes Settings");

        // Open Welcome and verify Minimize, Zoom, and ClosePane work there too.
        cx.update_window(handle, |_, window, cx| {
            let welcome = cx.new(|cx| WelcomeView::new(theme, window, cx));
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
            window.dispatch_action(close_pane.boxed_clone(), cx);
        })
        .unwrap();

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
        use crate::workspace::{BAR_LEFT, left_room};
        assert_eq!(left_room(true, 1.0), crate::controls::LG);
        assert_eq!(left_room(true, 0.8), crate::controls::LG);
        assert_eq!(left_room(false, 1.0), BAR_LEFT);
        assert!((left_room(false, 0.8) * 0.8) >= 78.0, "at 80% scale real left padding must be >= 78pt");
        assert!((left_room(false, 0.9) * 0.9) >= 78.0, "at 90% scale real left padding must be >= 78pt");
        assert_eq!(left_room(false, 1.2), BAR_LEFT);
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
    fn shell_and_view_menus_offer_new_thread_all_tabs_sessions_and_tab_layout(cx: &mut TestAppContext) {
        let _guard = lock_window();
        cx.update(|cx| {
            gpui_kit::init(cx);
            bind_keys(cx);
            set_menus(cx);
        });

        let new_thread = menu_action(cx, "Shell", "New Thread");
        assert!(new_thread.partial_eq(&NewThread));
        assert!(menu_action(cx, "View", "Show All Tabs").partial_eq(&ShowAllTabs));
        assert!(menu_action(cx, "View", "Show or Hide Sessions").partial_eq(&ToggleSessions));
        assert!(menu_action(cx, "View", "Vertical or Horizontal Tabs").partial_eq(&ToggleTabLayout));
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
                "---",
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
        assert!(menu_action(cx, "Help", "Welcome and Setup…").partial_eq(&OpenWelcome));
        assert!(menu_action(cx, "Help", "Open Config File").partial_eq(&OpenConfigFile));
        assert!(menu_action(cx, "Help", "Release Notes").partial_eq(&ReleaseNotes), "the Help menu has the page of the version that runs");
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
