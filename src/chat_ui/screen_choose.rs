//! Choosing a window shares it with one recipient and its original process
//! identity. Displays always go through the separate picture confirmation.

pub(super) mod target;

use super::screen_card::{self, Access};
use super::screen_offer::{self, Here, Line, Permit};
use super::screen_share::Stand;
use super::*;
use crate::screen::{Program, attended_ui as share};
use gpui_kit::{DismissEvent, Image, ObjectFit, StyledImage as _, img};
pub(super) use target::Picker;

// PopupMenu contributes 26 points of horizontal insets around the custom row.
const PICKER_WIDTH: f32 = 440.0;
const COLUMNS: usize = 2;
const GAP: f32 = 10.0;

struct Tile {
    scope: share::Scope,
    program: Option<Program>,
    name: String,
    title: String,
    recent: bool,
    icon: Option<Arc<Image>>,
    preview: Option<Arc<Image>>,
}

impl Tile {
    fn icon(&self, size: f32, theme: Theme) -> AnyElement {
        if let Some(icon) = &self.icon {
            return img(crate::picture_cache::source_of_bytes(icon)).size(px(size)).object_fit(ObjectFit::Contain).into_any_element();
        }
        if self.scope.is_display() {
            return glyph(assets::DESKTOP, size, theme.text_dim).into_any_element();
        }
        let app = screen_card::app_name(&self.scope);
        div().size(px(size)).flex_none().flex().items_center().justify_center().shaped(Form::Chip)
            .bg(theme.pill_hover).text_color(theme.text).text_size(px(size * 0.6)).font_weight(FontWeight::SEMIBOLD)
            .child(crate::graphemes::head(&app, 1).to_owned()).into_any_element()
    }

    fn draw(&self, index: usize, selected: bool, talk: bool, width: f32, theme: Theme, cx: &Context<Sheet>) -> AnyElement {
        let mut picture = div().relative().flex_none().w_full().aspect_ratio(16.0 / 10.0).overflow_hidden()
            .flex().items_center().justify_center().shaped(Form::Control).tone(&theme, Tone::Well)
            .border_1().border_color(if selected { theme.accent } else { design::edge_on(&theme, theme.card) });
        picture = if let Some(preview) = &self.preview {
            picture.child(img(crate::picture_cache::source_of_bytes(preview)).size_full().object_fit(ObjectFit::Contain))
        } else {
            picture.child(self.icon(32.0, theme))
        };
        if self.scope.is_display() {
            picture = picture.child(div().absolute().bottom(px(4.0)).max_w(relative(1.0)).truncate()
                .shaped(Form::Chip).px(px(6.0)).bg(theme.card).text_color(theme.warn)
                .text_size(px(11.0)).child(tr!("Entire display")));
        }
        if self.recent {
            picture = picture.child(div().absolute().top(px(5.0)).left(px(5.0)).max_w_full().truncate()
                .shaped(Form::Chip).px(px(6.0)).bg(theme.card).text_color(theme.text_dim)
                .text_size(px(11.0)).child(tr!("Recent")));
        }
        // Window tiles submit immediately. Offer the same single press on
        // every other window without changing the normal tile action.
        if talk && !selected && let share::Scope::Window { id, .. } = self.scope {
            let name = format!("screen-share-and-talk-{id}");
            let mic = round_button(SharedString::from(name.clone()), assets::MIC, theme, 24.0)
                .tooltip(widgets::tip(screen_card::share_and_talk_words(), None, None, theme))
                .on_click(cx.listener(move |sheet, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    sheet.selected = index;
                    sheet.submit(true, window, cx);
                }));
            picture = picture.child(div().absolute().top(px(5.0)).right(px(5.0)).rounded_full().bg(theme.card)
                .child(named(mic, || name)));
        }
        let app = screen_card::app_name(&self.scope);
        let caption = div().w_full().flex().items_center().gap(px(6.0))
            .child(div().flex_1().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text).child(self.title.clone()))
            .when(!self.scope.is_display() && app != self.title, |row| {
                row.child(div().max_w(relative(0.45)).truncate().text_size(px(11.0)).text_color(theme.text_dim).child(app))
            });
        let tile = div().id(SharedString::from(self.name.clone())).w(px(width)).flex_none().flex().flex_col().gap(px(5.0))
            .cursor_pointer().shaped(Form::Control).hover(move |el| el.bg(design::hover(&theme, Tone::Floating)))
            .tooltip(widgets::tip_of(screen_card::scope_words(&self.scope), None, theme))
            .on_click(cx.listener(move |sheet, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                sheet.selected = index;
                if sheet.display { cx.notify(); } else { sheet.submit(false, window, cx); }
            }))
            .child(picture).child(caption);
        let tile = named(tile, || self.name.clone());
        tile.when(selected && !self.scope.is_display(), |tile| named(tile, || "chat-screen-go".into())).into_any_element()
    }
}

struct Sheet {
    view: WeakEntity<ChatView>,
    menu: WeakEntity<PopupMenu>,
    picker: Picker,
    theme: Theme,
    windows: Vec<Tile>,
    displays: Vec<Tile>,
    display: bool,
    selected: usize,
    access: Access,
    unlisted: Option<String>,
    live: bool,
    scroll: gpui_kit::ScrollHandle,
    _keys: Subscription,
    #[cfg(all(windows, not(test)))]
    previews_open: Arc<std::sync::atomic::AtomicBool>,
}

impl Sheet {
    fn tiles(&self) -> &[Tile] {
        if self.display { &self.displays } else { &self.windows }
    }

    fn close(&self, cx: &mut App) {
        #[cfg(all(windows, not(test)))]
        self.previews_open.store(false, std::sync::atomic::Ordering::Release);
        self.menu.update(cx, |_, cx| cx.emit(DismissEvent)).ok();
    }

    fn submit(&self, talk: bool, window: &mut Window, cx: &mut App) {
        let Some(tile) = self.tiles().get(self.selected) else { return };
        let access = self.access.for_scope(self.display);
        self.view.update(cx, |chat, cx| {
            if talk && (self.display || self.live || !chat.can_share_and_talk(cx)
                || !self.picker.current(chat.share_agent(cx).as_deref(), chat.share_generation(cx), chat.screen_call(),
                    share::with(|ui| ui.control_stamp().0))) { return }
            chat.pick_to_show(tile.scope.clone(), tile.program, self.picker.clone(), access, window, cx);
            if talk && let share::Scope::Window { id, .. } = tile.scope {
                super::screen_strip::talk_when_ready(&self.picker, id, cx);
            }
        }).ok();
        self.close(cx);
    }

    fn switch_tab(&mut self, display: bool, cx: &mut Context<Self>) {
        if self.display == display || display && self.displays.is_empty() { return }
        self.display = display;
        self.selected = 0;
        self.scroll = gpui_kit::ScrollHandle::new();
        cx.notify();
    }

    fn width(window: &Window) -> f32 {
        (f32::from(crate::scale::viewport(window).width) - 72.0).clamp(210.0, PICKER_WIDTH - 26.0)
    }

    fn keys(window: &Window, menu: WeakEntity<PopupMenu>, cx: &mut Context<Self>) -> Subscription {
        use gpui_kit::Focusable as _;
        let (mine, view) = (window.window_handle(), cx.weak_entity());
        cx.intercept_keystrokes(move |event, window, cx| {
            let key = &event.keystroke;
            if window.window_handle() != mine || key.modifiers.modified()
                || !matches!(key.key.as_str(), "left" | "right" | "up" | "down" | "enter" | "tab") { return }
            let Ok(focus) = menu.read_with(cx, |menu, cx| menu.focus_handle(cx)) else { return };
            if !focus.is_focused(window) { return }
            cx.stop_propagation();
            view.update(cx, |sheet, cx| {
                match key.key.as_str() {
                    "tab" => sheet.switch_tab(!sheet.display, cx),
                    "enter" => {
                        if !crate::key_repeat::repeats(window, key) { sheet.submit(false, window, cx); }
                    }
                    direction => {
                        let last = sheet.tiles().len().saturating_sub(1);
                        let step = if matches!(direction, "left" | "right") { 1 } else { COLUMNS };
                        sheet.selected = if matches!(direction, "left" | "up") {
                            sheet.selected.saturating_sub(step)
                        } else { (sheet.selected + step).min(last) };
                        sheet.scroll.scroll_to_item(sheet.selected / COLUMNS);
                        cx.notify();
                    }
                }
            }).ok();
        })
    }

    fn tabs(&self, cx: &Context<Self>) -> Div {
        let mut tabs = crate::controls::segmented(self.theme);
        // The existing Windows translation is the operating system.
        let windows = if crate::i18n::english() { tr!("Windows") } else { tr!("App windows") };
        for (display, id, label) in [
            (false, "chat-screen-windows", windows),
            (true, "chat-screen-displays", tr!("Displays")),
        ] {
            let item = crate::controls::segment(id, label, self.display == display, self.theme)
                .on_click(cx.listener(move |sheet, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    sheet.switch_tab(display, cx);
                }));
            tabs = tabs.child(named(item, move || id.to_string()));
        }
        tabs
    }

    fn grid(&self, width: f32, height: f32, talk: bool, cx: &Context<Self>) -> AnyElement {
        let tiles = self.tiles();
        if tiles.is_empty() {
            let missing = !self.display && self.unlisted.is_some();
            let words = if missing { tr!("The windows could not be listed") } else if self.display { tr!("No displays available") } else { tr!("No window to show") };
            let empty = div().id("screen-empty").w_full().py(px(20.0)).flex().justify_center().text_color(self.theme.text_dim).child(words)
                .when_some(self.unlisted.clone().filter(|_| missing), |el, reason| el.tooltip(widgets::tip_of(reason, None, self.theme)));
            return named(empty, || if missing { "chat-screen-unlisted" } else { "chat-screen-none" }.to_owned()).into_any_element();
        }
        let tile_width = (width - GAP) / COLUMNS as f32;
        let height = height.min(2.0 * (tile_width / 1.6 + 22.0) + GAP);
        let mut grid = div().id(if self.display { "screen-display-grid" } else { "screen-window-grid" })
            .w_full().max_h(px(height)).overflow_y_scroll().track_scroll(&self.scroll).flex().flex_col().gap(px(GAP));
        for (row, group) in tiles.chunks(COLUMNS).enumerate() {
            let mut line = div().w_full().flex_none().flex().gap(px(GAP));
            for (col, tile) in group.iter().enumerate() {
                let index = row * COLUMNS + col;
                line = line.child(tile.draw(index, self.selected == index, talk, tile_width, self.theme, cx));
            }
            grid = grid.child(line);
        }
        grid.into_any_element()
    }
}

impl Render for Sheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let viewport = crate::scale::viewport(window);
        let width = Self::width(window);
        let height = (f32::from(viewport.height) - 220.0).clamp(76.0, 340.0);
        let agent = &self.picker.agent;
        let addressee = self.view.upgrade()
            .map(|chat| chat.read(cx).share_addressee(agent, cx))
            .unwrap_or_else(|| agent.clone());
        let title = if self.display { tr_f!("Share a display with {agent}", agent = addressee) }
            else { tr_f!("Share a window with {agent}", agent = addressee) };
        let title = div().flex_1().min_w_0().truncate().text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.text).child(title);
        let cancel = round_button("chat-screen-cancel", assets::CLOSE, theme, 28.0)
            .tooltip(widgets::tip_of(tr!("Cancel").to_string(), None, theme))
            .on_click(cx.listener(|sheet, _: &ClickEvent, _, cx| sheet.close(cx)));
        let head = div().w_full().flex().items_center().gap(px(8.0))
            .child(named(title, || "chat-screen-card-title".into())).child(named(cancel, || "chat-screen-cancel".into()));
        let mut sheet = div().id("screen-picker").w(px(width)).flex().flex_col().gap(px(12.0)).py(px(8.0))
            .on_click(|_, _, cx| cx.stop_propagation()).child(head);
        if !self.tiles().is_empty() {
            if self.display {
                sheet = sheet.child(div().text_color(theme.text_dim).text_size(px(12.0)).child(tr!("View only")));
            } else {
                let weak = cx.weak_entity();
                sheet = sheet.child(screen_card::access_control(self.access, agent, theme, move |access, cx| {
                    weak.update(cx, |sheet, cx| { sheet.access = access; cx.notify(); }).ok();
                }));
                if self.access == Access::ActBlockRisk {
                    sheet = sheet.child(div().text_color(theme.warn).text_size(px(12.0)).child(tr!("Risky actions are blocked.")));
                }
            }
        }
        let mut foot = div().w_full().flex().flex_wrap().items_center().gap(px(6.0));
        if !self.displays.is_empty() { foot = foot.child(self.tabs(cx)); }
        foot = foot.child(div().flex_1());
        if self.live {
            let stop = widgets::button("screen-picker-stop", tr!("Stop"), widgets::Kind::Quiet, theme)
                .on_click(cx.listener(|sheet, _: &ClickEvent, window, cx| {
                    sheet.view.update(cx, |chat, cx| {
                        if share::with(|ui| ui.control_stamp().0 == sheet.picker.generation) {
                            chat.press_share(share::Intent::Stop, window, cx);
                        }
                    }).ok();
                    sheet.close(cx);
                }));
            foot = foot.child(named(stop, || "chat-screen-picker-stop".into()));
        }
        let talk = !self.display && !self.live && !self.windows.is_empty() && self.picker.call.is_none()
            && self.view.upgrade().is_some_and(|view| view.read(cx).can_share_and_talk(cx));
        if talk {
            foot = foot.child(screen_card::share_and_talk(theme)
                .on_click(cx.listener(|sheet, _: &ClickEvent, window, cx| sheet.submit(true, window, cx))));
        }
        if self.display && !self.displays.is_empty() {
            let go = widgets::button("chat-screen-go", tr!("Share"), widgets::Kind::Primary, theme)
                .on_click(cx.listener(|sheet, _: &ClickEvent, window, cx| sheet.submit(false, window, cx)));
            foot = foot.child(named(go, || "chat-screen-go".into()));
        }
        sheet = sheet.child(self.grid(width, height, talk, cx))
            .child(div().w_full().text_size(px(11.0)).text_color(theme.text_dim)
                .child(screen_card::note_words(share::Note::PicturesLeave, agent)))
            .when(talk || !self.displays.is_empty() || self.live, |sheet| sheet.child(foot));
        named(sheet, || "chat-screen-card-strip".into())
    }
}

/// Keep the specific restart, trial and unchecked guidance from the permission
/// probe. A denied picker never enumerates displays or starts capturing.
fn permission(menu: PopupMenu, view: WeakEntity<ChatView>, theme: Theme, here: Here) -> PopupMenu {
    let restart = here.why == Some(screen_offer::Why::Restart);
    menu.item(crate::controls::menu_item(move |_, _| {
        let mut card = div().flex().flex_col().items_center().gap(px(8.0)).py(px(14.0)).px(px(8.0))
            .text_size(px(12.0)).text_color(theme.text_dim).child(glyph(assets::DESKTOP, 24.0, theme.text));
        for line in screen_offer::lines(&here) {
            match line {
                Line::Says { name: "chat-screen-unlisted", .. } => {}
                Line::Says { name, words, tip } => {
                    let title = name == "chat-screen-blind";
                    let words = if title { tr!("Allow Screen Recording").to_string() } else { words };
                    let label = div().id(name).when(title, |el| el.font_weight(FontWeight::SEMIBOLD).text_color(theme.text))
                        .when_some(tip.filter(|_| name == "chat-screen-copy"), |el, tip| el.tooltip(widgets::tip_of(tip, None, theme)))
                        .child(words);
                    card = card.child(named(label, || name.to_string()));
                }
                Line::Permissions { name, words } => {
                    let button = widgets::button(name, words, widgets::Kind::Primary, theme);
                    card = card.child(named(button, || name.to_string()));
                }
            }
        }
        card
    }).disabled(restart).on_click(move |_, _, cx| {
        view.update(cx, |_, cx| cx.emit(ChatEvent::OpenPermissions)).ok();
    }))
}

pub(super) fn rows(menu: PopupMenu, view: &WeakEntity<ChatView>, picker: Picker, theme: Theme, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let here = screen_offer::here();
    if here.permit == Permit::Denied {
        if here.why == Some(screen_offer::Why::Looking) {
            let view = view.clone();
            let mut checked = here.clone();
            cx.spawn_in(window, async move |menu, cx| {
                checked.why = Some(cx.background_executor().spawn(async { screen_offer::told() }).await);
                menu.update_in(cx, move |menu, window, cx| {
                    menu.rebuild(window, cx, move |menu, _, _| permission(menu, view, theme, checked));
                }).ok();
            }).detach();
        }
        return permission(menu, view.clone(), theme, here);
    }
    // The offer is already in desktop stacking order. When the picker has
    // focus, the first external window is the most recent usable target.
    let mut offered = here.windows;
    #[cfg(all(target_os = "macos", not(test)))]
    let front = if crate::flavour::scripted() { None } else {
        objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication().map(|app| app.processIdentifier())
    };
    #[cfg(not(all(target_os = "macos", not(test))))]
    let front = None;
    let external = |item: &screen_offer::Offered| item.program.pid != std::process::id() as i32
        && !item.window.app.trim().eq_ignore_ascii_case("Cursio");
    let recent = offered.iter().position(|item| external(item) && Some(item.program.pid) == front)
        .or_else(|| offered.iter().position(external));
    if let Some(index) = recent { offered[..=index].rotate_right(1); }
    let windows = offered.into_iter().enumerate().map(|(index, offered)| {
        let title = offered.caption();
        let seen = offered.window;
        let scope = share::Scope::Window { id: seen.id, app: seen.app, title: seen.title };
        let name = if index == 0 { "chat-screen-window".to_owned() } else { format!("chat-screen-window-{}", seen.id) };
        let title = if title.is_empty() { screen_card::app_name(&scope) } else { title };
        Tile { scope, program: Some(offered.program), name, title, recent: index == 0 && recent.is_some(), icon: None, preview: None }
    }).collect::<Vec<_>>();
    let displays = share::displays().into_iter().filter_map(|scope| {
        let share::Scope::Display { id, name } = &scope else { return None };
        let title = if name.trim().is_empty() { tr_f!("Display {id}", id = id) } else { target::label(name) };
        Some(Tile { title, name: format!("chat-screen-display-{id}"), scope, program: None, recent: false, icon: None, preview: None })
    }).collect::<Vec<_>>();
    let (current, access) = share::with(|ui| {
        let Some(live) = ui.live() else { return (None, Access::Watch) };
        let access = if live.reach == share::Reach::Work {
            super::screen_strip::active_mode(ui.control_stamp().0, cx)
        }
            else if ui.owner().and_then(|owner| crate::screen::attended_host::station::the_app()?.session_options(owner))
                .is_some_and(|(_, marks, _)| marks) { Access::Point }
            else { Access::Watch };
        (Some(live.scope.clone()), access)
    });
    let display = current.as_ref().is_some_and(share::Scope::is_display) || windows.is_empty() && !displays.is_empty();
    let matched = if display { &displays } else { &windows }.iter().position(|tile| Some(&tile.scope) == current.as_ref());
    let selected = matched.unwrap_or(0);
    let access = if current.is_some() && !display { access } else { Access::default() };
    let popup = cx.weak_entity();
    let sheet = cx.new(|cx: &mut Context<Sheet>| {
        let keys = Sheet::keys(window, popup.clone(), cx);
        let sheet = Sheet {
            view: view.clone(), menu: popup, picker, theme, windows, displays, display, selected, access,
            scroll: gpui_kit::ScrollHandle::new(), _keys: keys,
            unlisted: here.unlisted, live: current.is_some(),
            #[cfg(all(windows, not(test)))]
            previews_open: Arc::new(std::sync::atomic::AtomicBool::new(true)),
        };
        sheet.scroll.scroll_to_item(selected / COLUMNS);
        #[cfg(all(windows, not(test)))]
        if !sheet.windows.is_empty() && !crate::flavour::scripted() {
            windows_previews::start(&sheet, window, cx);
        }
        #[cfg(all(target_os = "macos", not(test)))]
        if here.permit == Permit::Given && !sheet.windows.is_empty() {
            previews::start(window, cx);
        }
        sheet
    });
    // The children own activation. Do not light the entire sheet as one menu row.
    let row = crate::controls::menu_item(move |_, _| sheet.clone()).disabled(true);
    menu.max_w(px(PICKER_WIDTH)).item(row)
}

fn taken(name: &'static str) -> PopupMenuItem {
    crate::controls::menu_item(move |_, _| {
        named(div().text_size(px(MENU_WORDS)).child(tr!("Another Thread is showing its screen")), || name.into())
    }).disabled(true)
}

pub(super) fn list(view: WeakEntity<ChatView>, picker: Picker, theme: Theme, stand: Stand) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |menu, window, cx| match stand {
        Stand::Free | Stand::Mine => rows(menu, &view, picker.clone(), theme, window, cx),
        Stand::Taken => menu.item(taken("chat-screen-taken")),
    }
}

pub(super) fn listed(view: WeakEntity<ChatView>, picker: Picker, theme: Theme, stand: Stand, asking: bool) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |menu, _, _| match stand {
        Stand::Free => {
            // Opening an unrelated overflow menu must never start capture.
            let (view, picker) = (view.clone(), picker.clone());
            let words = tr_f!("Share a window with {agent}", agent = picker.agent);
            menu.item(crate::controls::menu_item(move |_, _| named(div().text_size(px(MENU_WORDS)).child(words.clone()), || "chat-more-screen".into()))
                .on_click(move |event, window, cx| {
                    let (view, picker, at) = (view.clone(), picker.clone(), event.position());
                    window.defer(cx, move |window, cx| {
                        view.update(cx, |chat, cx| {
                            let generation = share::with(|ui| ui.control_stamp().0);
                            if picker.current(chat.share_agent(cx).as_deref(), chat.share_generation(cx), chat.screen_call(), generation) {
                                chat.open_popup_with("chat-screen-list", at, Anchor::BottomRight,
                                    move |menu, view, _, window, cx| rows(menu, &view, picker, theme, window, cx), window, cx);
                            }
                        }).ok();
                    });
                }))
        }
        Stand::Taken => menu.item(taken("chat-more-screen")),
        Stand::Mine => {
            let (words, intent) = if asking { (tr!("Cancel"), share::Intent::Cancel) } else { (tr!("Stop"), share::Intent::Stop) };
            let view = view.clone();
            menu.item(crate::controls::menu_item(move |_, _| named(div().w_full().text_size(px(MENU_WORDS)).child(words), || "chat-more-screen".into()))
                .on_click(move |_, window, cx| {
                    view.update(cx, |this, cx| this.press_share(intent, window, cx)).ok();
                }))
        }
    }
}

/// Single-window Quartz snapshots stay in memory and never enter the Thread's
/// attachments. Only an open sheet that passed the recording check requests any.
#[cfg(all(target_os = "macos", not(test)))]
mod previews {
    use super::*;
    use core_graphics::{base::kCGImageAlphaPremultipliedLast, color_space::CGColorSpace, context::CGContext,
        geometry::{CGPoint, CGRect, CGSize}, window};
    use gpui_kit::ImageFormat;

    fn png(pixels: image::DynamicImage) -> Option<Arc<Image>> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        pixels.write_to(&mut bytes, image::ImageFormat::Png).ok()?;
        Some(Arc::new(Image::from_bytes(ImageFormat::Png, bytes.into_inner())))
    }

    fn icon(pid: i32) -> Option<Vec<u8>> {
        use objc2::{ClassType, msg_send, rc::Retained};
        use objc2_app_kit::NSRunningApplication;
        // SAFETY: AppKit's class method accepts pid_t and returns a nullable
        // NSRunningApplication. Read its icon on the window thread only.
        let running: Option<Retained<NSRunningApplication>> = unsafe {
            msg_send![NSRunningApplication::class(), runningApplicationWithProcessIdentifier: pid]
        };
        Some(running?.icon()?.TIFFRepresentation()?.to_vec())
    }

    fn snapshot(id: u32, program: Program) -> Option<Arc<Image>> {
        use crate::screen::{attended_mac::process_started, recording, windows_on_screen};
        unsafe extern "C" { static CGRectNull: CGRect; }
        let current = || recording() && program.started.is_some() && process_started(program.pid) == program.started
            && windows_on_screen().is_ok_and(|all| all.iter().any(|w| w.id == id && w.pid == program.pid));
        if id == 0 || program.pid == std::process::id() as i32 || !current() { return None }
        // SAFETY: Quartz defines this immutable constant for the window's own bounds.
        let frame = window::create_image(unsafe { CGRectNull }, window::kCGWindowListOptionIncludingWindow,
            id, window::kCGWindowImageBoundsIgnoreFraming)?;
        let (w, h) = (frame.width(), frame.height());
        if w == 0 || h == 0 || !current() { return None }
        let scale = (336.0 / w as f64).min(210.0 / h as f64).min(1.0);
        let (w, h) = ((w as f64 * scale).round().max(1.0) as usize, (h as f64 * scale).round().max(1.0) as usize);
        let mut bitmap = CGContext::create_bitmap_context(None, w, h, 8, w * 4, &CGColorSpace::create_device_rgb(), kCGImageAlphaPremultipliedLast);
        bitmap.draw_image(CGRect::new(&CGPoint::new(0.0, 0.0), &CGSize::new(w as f64, h as f64)), &frame);
        png(image::DynamicImage::ImageRgba8(image::RgbaImage::from_raw(w as u32, h as u32, bitmap.data().to_vec())?))
    }

    pub(super) fn start(window: &Window, cx: &mut Context<Sheet>) {
        cx.on_release_in(window, |sheet, window, cx| {
            for tile in &sheet.windows {
                for image in tile.preview.iter().chain(&tile.icon) {
                    crate::picture_cache::let_go_of_this(image, window, cx);
                }
            }
        }).detach();
        cx.spawn_in(window, async move |sheet, cx| {
            let mut icons = HashMap::new();
            loop {
                let started = Instant::now();
                let Ok(count) = sheet.read_with(cx, |sheet, _| if sheet.display { 0 } else { sheet.windows.len() }) else { break };
                for index in 0..count {
                    let Ok(Some((id, program, app))) = sheet.read_with(cx, |sheet, _| {
                        if sheet.display { return None }
                        let tile = sheet.windows.get(index)?;
                        let share::Scope::Window { id, .. } = &tile.scope else { return None };
                        let program = tile.program?;
                        Some((*id, program, if icons.contains_key(&program.pid) { None } else { icon(program.pid) }))
                    }) else { break };
                    let (preview, icon) = cx.background_executor().spawn(async move {
                        let icon = app.and_then(|data| image::load_from_memory(&data).ok()).and_then(|image| png(image.thumbnail(64, 64)));
                        (snapshot(id, program), icon)
                    }).await;
                    let icon = icons.entry(program.pid).or_insert(icon).clone();
                    if sheet.update_in(cx, |sheet, window, cx| {
                        let tile = &mut sheet.windows[index];
                        tile.icon = icon;
                        if let Some(old) = std::mem::replace(&mut tile.preview, preview)
                            && tile.preview.as_ref().is_none_or(|new| old.id != new.id)
                        {
                            window.defer(cx, move |window, cx| crate::picture_cache::let_go_of_this(&old, window, cx));
                        }
                        cx.notify();
                    }).is_err() { return }
                }
                cx.background_executor().timer(Duration::from_secs(2).saturating_sub(started.elapsed()).max(Duration::from_millis(100))).await;
            }
        }).detach();
    }
}

#[cfg(all(windows, not(test)))]
mod windows_previews {
    use super::*;
    use std::sync::atomic::Ordering;

    fn visible(sheet: &Sheet, index: usize, window: &Window, cx: &App) -> Option<(u32, i32)> {
        if !sheet.previews_open.load(Ordering::Acquire) || sheet.display || !window.is_visible()
            || sheet.menu.upgrade().is_none() { return None }
        let row = sheet.scroll.bounds_for_item(index / COLUMNS)?;
        let area = sheet.scroll.bounds();
        let offset = sheet.scroll.offset().y;
        if row.bottom() + offset <= area.top() || row.top() + offset >= area.bottom() { return None }
        let tile = sheet.windows.get(index)?;
        let share::Scope::Window { id, .. } = tile.scope else { return None };
        let generation = share::with(|ui| ui.control_stamp().0);
        let current = sheet.view.read_with(cx, |chat, cx| {
            sheet.picker.current(chat.share_agent(cx).as_deref(), chat.share_generation(cx), chat.screen_call(), generation)
        }).ok()?;
        current.then_some((id, tile.program?.pid))
    }

    pub(super) fn start(sheet: &Sheet, window: &Window, cx: &mut Context<Sheet>) {
        let Some(menu) = sheet.menu.upgrade() else { return };
        cx.subscribe(&menu, |sheet, _, _: &DismissEvent, _| {
            sheet.previews_open.store(false, Ordering::Release);
        }).detach();
        cx.on_release(|sheet, _| sheet.previews_open.store(false, Ordering::Release)).detach();
        cx.on_release_in(window, |sheet, window, cx| {
            for image in sheet.windows.iter().filter_map(|tile| tile.preview.as_ref()) {
                crate::picture_cache::let_go_of_this(image, window, cx);
            }
        }).detach();
        let open = sheet.previews_open.clone();
        let mut last = vec![None::<Instant>; sheet.windows.len()];
        cx.spawn_in(window, async move |sheet, cx| {
            // One outstanding capture. New rows get priority over refreshes.
            while open.load(Ordering::Acquire) {
                let Ok(next) = sheet.update_in(cx, |sheet, window, cx| {
                    last.iter().enumerate()
                        .filter(|(_, stamp)| stamp.is_none_or(|at| at.elapsed() >= Duration::from_secs(2)))
                        .filter_map(|(i, stamp)| Some((*stamp, i, visible(sheet, i, window, cx)?)))
                        .min_by_key(|(stamp, ..)| *stamp)
                }) else { break };
                if let Some((_, index, (ticket, pid))) = next {
                    last[index] = Some(Instant::now());
                    let live = open.clone();
                    let preview = cx.background_executor().spawn(async move {
                        let bytes = crate::screen::attended_win::platform::thumbnail(ticket, pid, live)?;
                        Some(Arc::new(Image::from_bytes(gpui_kit::ImageFormat::Png, bytes)))
                    }).await;
                    if !open.load(Ordering::Acquire) { break }
                    if sheet.update_in(cx, |sheet, window, cx| {
                        if visible(sheet, index, window, cx) != Some((ticket, pid)) { return }
                        let tile = &mut sheet.windows[index];
                        if tile.preview.is_none() && preview.is_none() { return }
                        if let Some(old) = std::mem::replace(&mut tile.preview, preview) {
                            window.defer(cx, move |window, cx| crate::picture_cache::let_go_of_this(&old, window, cx));
                        }
                        cx.notify();
                    }).is_err() { break }
                }
                cx.background_executor().timer(Duration::from_millis(100)).await;
            }
        }).detach();
    }
}
