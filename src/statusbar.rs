//! The icon in the menu bar. A plain left click opens the quick-entry bar (`menubar_click`), a right click opens a short list (the
//! window, a new tab, the agents that ask, the settings, and under "More" what is rarely wanted); a click with option held shows or
//! hides the window at once. `click_of` is the whole rule, apart from the system.

use crate::config::MenubarClick;
use crate::hotkey::{self, Hotkey};
use crate::summon::{self, Command};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{AllocAnyThread, DefinedClass, MainThreadMarker, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSBezierPath, NSColor, NSCompositingOperation, NSControlStateValueOff,
    NSControlStateValueOn, NSEventMask, NSEventModifierFlags, NSEventType, NSGraphicsContext,
    NSImage, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem,
};
use objc2_foundation::{NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};
use std::cell::{Cell, OnceCell};

/// Which button of the mouse was let go of on the icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
}

/// The keys held with a click that change what it means.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub option: bool,
    /// The system's own right click on a trackpad or a one-button mouse.
    pub control: bool,
    /// Shift or Command: not a plain click.
    pub other: bool,
}

/// What a click on the icon asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    /// The quick-entry bar.
    Bar,
    /// The list.
    Menu,
    /// The window is shown, or sent away.
    ToggleWindow,
    /// The microphone is open, and the click closes it.
    StopDictation,
}

/// What a click on the icon is, from the button, the keys held, what `menubar_click` says and whether dictation is listening.
/// Option shows or hides the window whatever else is true, as it always did. Then the menu: the right button, Control (the system's
/// own right click) or any other key held. A plain left click is the bar, or the menu where the setting says `menu`; while dictation
/// listens, the bar's click closes the microphone instead (the menu's own Dictate row says Stop Dictating, and is still there).
pub fn click_of(button: Button, held: Held, setting: MenubarClick, listening: bool) -> Click {
    if held.option {
        return Click::ToggleWindow;
    }
    if button == Button::Right || held.control || held.other {
        return Click::Menu;
    }
    match setting {
        MenubarClick::Menu => Click::Menu,
        MenubarClick::Bar if listening => Click::StopDictation,
        MenubarClick::Bar => Click::Bar,
    }
}

struct Ivars {
    item: OnceCell<Retained<NSStatusItem>>,
    menu: OnceCell<Retained<NSMenu>>,
    /// What a plain click opens, as the config says (`menubar_click`).
    setting: Cell<MenubarClick>,
    /// The microphone is open.
    listening: Cell<bool>,
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements and `Target` does
    // not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[ivars = Ivars]
    struct Target;

    unsafe impl NSObjectProtocol for Target {}

    impl Target {
        /// The icon was clicked.
        #[unsafe(method(clicked:))]
        fn clicked(&self, _sender: Option<&AnyObject>) {
            let Some(mtm) = MainThreadMarker::new() else {
                return;
            };
            let event = NSApplication::sharedApplication(mtm).currentEvent();
            let (button, held) = event.map_or((Button::Left, Held::default()), |event| {
                let flags = event.modifierFlags();
                let button = match event.r#type() {
                    NSEventType::RightMouseUp | NSEventType::RightMouseDown => Button::Right,
                    _ => Button::Left,
                };
                let held = Held {
                    option: flags.contains(NSEventModifierFlags::Option),
                    control: flags.contains(NSEventModifierFlags::Control),
                    other: flags.intersects(NSEventModifierFlags::Shift | NSEventModifierFlags::Command),
                };
                (button, held)
            });
            let ivars = self.ivars();
            match click_of(button, held, ivars.setting.get(), ivars.listening.get()) {
                Click::ToggleWindow => summon::send(Command::Toggle),
                Click::Bar => summon::send(Command::QuickEntry),
                // A tap of the dictation key, which ends the listening that is going on.
                Click::StopDictation => summon::send(Command::Dictate),
                Click::Menu => {
                    if let (Some(item), Some(menu)) = (ivars.item.get(), ivars.menu.get()) {
                        // A menu on the item opens on a click; it is taken off again
                        // so that the next click is told of again.
                        item.setMenu(Some(menu));
                        if let Some(button) = item.button(mtm) {
                            // SAFETY: the button is live, and this runs on the main
                            // thread, in a click handler.
                            unsafe { button.performClick(None) };
                        }
                        item.setMenu(None);
                    }
                }
            }
        }

        /// A menu item was chosen.
        #[unsafe(method(pick:))]
        fn pick(&self, sender: Option<&AnyObject>) {
            let tag = sender
                .and_then(|sender| sender.downcast_ref::<NSMenuItem>())
                .map(|item| item.tag());
            if let Some(command) = tag.and_then(Command::from_tag) {
                summon::send(command);
            }
        }
    }
);

impl Target {
    fn new() -> Retained<Self> {
        let this = Self::alloc().set_ivars(Ivars {
            item: OnceCell::new(),
            menu: OnceCell::new(),
            setting: Cell::new(MenubarClick::default()),
            listening: Cell::new(false),
        });
        // SAFETY: `NSObject`'s `init` is its designated initializer.
        unsafe { msg_send![super(this), init] }
    }
}

/// The mark's pebble: the outline of the icon's mascot (`icon/art/mascot_light.png`), 15 points high on a canvas of 18 with y
/// up, in 72 points round it. It is smoothed to ten harmonics, which is nowhere more than a tenth of a point off the picture's edge.
const MARK_BODY: [(f64, f64); 72] = [
        (14.67, 8.99), (14.95, 8.37), (15.11, 7.72), (15.12, 7.07),
        (14.95, 6.44), (14.60, 5.89), (14.10, 5.44), (13.48, 5.12),
        (12.82, 4.90), (12.16, 4.78), (11.55, 4.70), (11.02, 4.61),
        (10.55, 4.49), (10.13, 4.31), (9.74, 4.07), (9.35, 3.76),
        (8.94, 3.38), (8.48, 2.93), (7.95, 2.46), (7.34, 2.01),
        (6.66, 1.67), (5.95, 1.52), (5.27, 1.61), (4.68, 1.96),
        (4.22, 2.53), (3.91, 3.21), (3.71, 3.93), (3.59, 4.62),
        (3.50, 5.25), (3.43, 5.82), (3.38, 6.34), (3.34, 6.83),
        (3.31, 7.30), (3.28, 7.74), (3.25, 8.16), (3.20, 8.57),
        (3.15, 8.99), (3.11, 9.41), (3.10, 9.84), (3.09, 10.29),
        (3.08, 10.76), (3.03, 11.28), (2.96, 11.87), (2.89, 12.53),
        (2.86, 13.26), (2.93, 14.01), (3.13, 14.74), (3.47, 15.38),
        (3.96, 15.90), (4.56, 16.26), (5.24, 16.45), (5.95, 16.48),
        (6.66, 16.34), (7.33, 16.07), (7.95, 15.70), (8.50, 15.27),
        (8.99, 14.84), (9.41, 14.42), (9.79, 14.04), (10.15, 13.70),
        (10.49, 13.38), (10.81, 13.07), (11.13, 12.77), (11.43, 12.47),
        (11.74, 12.16), (12.05, 11.85), (12.37, 11.54), (12.72, 11.21),
        (13.09, 10.86), (13.49, 10.47), (13.90, 10.04), (14.31, 9.54),
];
/// The pebble's eyes, which are cut out: centre, length, width and how far the long side leans to the right, in the same points (y is up, so a
/// negative number leans it to the left, as the creature's eyes lean: 8 degrees in the matte pair, `build173_mascot_matte_everywhere`).
/// A little larger than the icon's, so that they stay open when a point is one pixel.
const MARK_EYES: [(f64, f64, f64, f64, f64); 2] = [(7.01, 9.07, 3.5, 1.8, -8.0), (9.90, 9.73, 3.5, 1.8, -8.0)];
/// The dot of `mark`: its centre and radius in the same points, and the clearance the pebble gives it.
const MARK_DOT: (f64, f64) = (15.3, 2.7);
const MARK_DOT_RADIUS: f64 = 2.3;
const MARK_CLEARANCE: f64 = 0.7;

/// A pill with its centre at (x, y), `length` long and `width` across, its long side leaning `lean` degrees to the right of upright.
fn pill((x, y, length, width, lean): (f64, f64, f64, f64, f64)) -> Retained<NSBezierPath> {
    use std::f64::consts::PI;
    let (radius, reach) = (width / 2.0, (length - width) / 2.0);
    let (sin, cos) = lean.to_radians().sin_cos();
    let path = NSBezierPath::bezierPath();
    // The round end at the top, from its right side over to its left, and then the one at the foot.
    for (end, turn) in [(1.0, 0.0), (-1.0, PI)] {
        for step in 0..=12 {
            let angle = turn + PI * f64::from(step) / 12.0;
            let (across, along) = (radius * angle.cos(), end * reach + radius * angle.sin());
            let point = NSPoint::new(x + across * cos + along * sin, y - across * sin + along * cos);
            if end > 0.0 && step == 0 {
                path.moveToPoint(point);
            } else {
                path.lineToPoint(point);
            }
        }
    }
    path.closePath();
    path
}

/// The mark: the pebble of the app's icon in one colour, its two eyes cut out. The system tints a template image to suit the
/// menu bar. With `mark`, a dot sits in the corner the pebble leaves free: the way to say that something waits, that does not
/// depend on how the menu bar is coloured (a tint is not honoured there: it came out black).
fn draw_mark(mark: bool) {
    NSColor::blackColor().set();
    let context = NSGraphicsContext::currentContext();
    let compose = |operation: NSCompositingOperation| {
        if let Some(context) = &context {
            context.setCompositingOperation(operation);
        }
    };
    let body = NSBezierPath::bezierPath();
    for (i, &(x, y)) in MARK_BODY.iter().enumerate() {
        if i == 0 {
            body.moveToPoint(NSPoint::new(x, y));
        } else {
            body.lineToPoint(NSPoint::new(x, y));
        }
    }
    body.closePath();
    compose(NSCompositingOperation::SourceOver);
    body.fill();
    compose(NSCompositingOperation::Clear);
    for eye in MARK_EYES {
        pill(eye).fill();
    }
    if mark {
        let disc = |radius: f64| {
            NSBezierPath::bezierPathWithOvalInRect(NSRect::new(
                NSPoint::new(MARK_DOT.0 - radius, MARK_DOT.1 - radius),
                NSSize::new(2.0 * radius, 2.0 * radius),
            ))
        };
        disc(MARK_DOT_RADIUS + MARK_CLEARANCE).fill();
        compose(NSCompositingOperation::SourceOver);
        disc(MARK_DOT_RADIUS).fill();
    }
}

fn mark_image(mark: bool) -> Retained<NSImage> {
    let drawing = RcBlock::new(move |_: NSRect| -> Bool {
        draw_mark(mark);
        Bool::YES
    });
    let image = NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(18.0, 18.0), false, &drawing);
    image.setTemplate(true);
    image
}

fn text(string: &str) -> Retained<NSString> {
    NSString::from_str(string)
}

/// What the menu is made of, apart from how it is drawn.
#[derive(Debug, PartialEq)]
enum Row {
    Item { title: &'static str, command: Command },
    Submenu { title: &'static str, rows: Vec<Row> },
    Separator,
}

/// The list a click on the icon opens. What is wanted every day is in it; what
/// is wanted now and then (voice, the screen, the rail, where the window comes
/// from) is behind "More", and what is only a setting is in the settings.
/// `dictation` and `region` say whether those are on.
fn plan(dictation: bool, region: bool) -> Vec<Row> {
    let mut more = Vec::new();
    if dictation {
        more.push(Row::Item { title: tr!("Dictate"), command: Command::Dictate });
    }
    if region {
        more.push(Row::Item { title: tr!("Point at the screen"), command: Command::PointAtScreen });
    }
    if !more.is_empty() {
        more.push(Row::Separator);
    }
    more.push(Row::Item { title: tr!("Agent Rail"), command: Command::ToggleRail });
    more.push(Row::Item { title: tr!("Drop Down From the Top"), command: Command::ToggleDropdown });
    more.push(Row::Item { title: tr!("Over Full-Screen Apps"), command: Command::ToggleFullscreen });
    vec![
        Row::Item { title: tr!("Quick Entry\u{2026}"), command: Command::QuickEntry },
        Row::Item { title: tr!("Show Cursio"), command: Command::Toggle },
        Row::Item { title: tr!("New Tab"), command: Command::NewTab },
        Row::Item { title: tr!("Answer Agents"), command: Command::Inbox },
        Row::Item { title: tr!("Go to the Next Agent That Waits for You"), command: Command::NextWaiting },
        Row::Separator,
        Row::Submenu { title: tr!("More"), rows: more },
        Row::Item { title: tr!("Settings\u{2026}"), command: Command::Settings },
        Row::Separator,
        Row::Item { title: tr!("Quit Cursio"), command: Command::Quit },
    ]
}

/// How a menu shows a shortcut next to an item, as the system shows one when
/// it is a letter; otherwise it is part of the title.
fn with_shortcut(title: &str, hotkey: Option<Hotkey>) -> (String, String, NSEventModifierFlags) {
    let none = NSEventModifierFlags::empty();
    match hotkey {
        Some(hotkey) => match hotkey.menu_key() {
            Some(key) => {
                let mut mask = NSEventModifierFlags::empty();
                if hotkey.modifiers & hotkey::CTRL != 0 {
                    mask |= NSEventModifierFlags::Control;
                }
                if hotkey.modifiers & hotkey::ALT != 0 {
                    mask |= NSEventModifierFlags::Option;
                }
                if hotkey.modifiers & hotkey::SHIFT != 0 {
                    mask |= NSEventModifierFlags::Shift;
                }
                if hotkey.modifiers & hotkey::CMD != 0 {
                    mask |= NSEventModifierFlags::Command;
                }
                (title.to_string(), key.to_string(), mask)
            }
            None => (format!("{title}  {}", hotkey.describe()), String::new(), none),
        },
        None => (title.to_string(), String::new(), none),
    }
}

pub struct StatusItem {
    item: Retained<NSStatusItem>,
    _target: Retained<Target>,
    toggle: Retained<NSMenuItem>,
    dropdown: Retained<NSMenuItem>,
    fullscreen: Retained<NSMenuItem>,
    rail: Retained<NSMenuItem>,
    /// The item that starts and ends dictation, when it is on.
    dictate: Option<Retained<NSMenuItem>>,
    /// The mark, and the mark with a dot.
    plain: Retained<NSImage>,
    marked: Retained<NSImage>,
    asking: Cell<bool>,
}

/// The shortcuts that the menu shows beside its rows; `None` is a shortcut that is off or was not had.
#[derive(Clone, Copy, Debug, Default)]
pub struct Keys {
    /// Shows and hides the window.
    pub window: Option<Hotkey>,
    /// Whether to offer dictation, with its shortcut when it has one.
    pub dictation: Option<Option<Hotkey>>,
    /// Brings the card of the agent that wants the user most.
    pub inbox: Option<Hotkey>,
    /// Whether to offer drawing a frame round something on the screen, with its shortcut.
    pub region: Option<Option<Hotkey>>,
    /// Goes to the agent that has waited longest.
    pub waiting: Option<Hotkey>,
    /// Opens the quick-entry bar.
    pub quick: Option<Hotkey>,
}

impl StatusItem {
    /// `problems` are things to tell at the top of the menu: the shortcuts
    /// that could not be had; `keys` are the ones that could.
    pub fn new(keys: Keys, problems: &[String], mtm: MainThreadMarker) -> StatusItem {
        let Keys { window: hotkey, dictation, inbox, region, waiting, quick } = keys;
        let target = Target::new();
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(-1.0);

        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);

        for problem in problems {
            // No action: the system shows it dimmed.
            // SAFETY: an item without an action needs no target.
            let note = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(mtm.alloc(), &text(problem), None, &text(""))
            };
            note.setEnabled(false);
            menu.addItem(&note);
        }
        if !problems.is_empty() {
            menu.addItem(&NSMenuItem::separatorItem(mtm));
        }

        // The shortcut that goes with an entry, when it has one.
        let shortcut = |command: Command| -> (Option<Hotkey>, bool) {
            match command {
                Command::Toggle => (hotkey, true),
                Command::Dictate => (dictation.flatten(), true),
                Command::Inbox => (inbox, true),
                Command::PointAtScreen => (region.flatten(), true),
                Command::NextWaiting => (waiting, true),
                Command::QuickEntry => (quick, true),
                Command::Quit => (None, false),
                _ => (None, true),
            }
        };
        let mut made: Vec<(Command, Retained<NSMenuItem>)> = Vec::new();
        fn fill(
            into: &NSMenu,
            rows: &[Row],
            mtm: MainThreadMarker,
            target: &Retained<Target>,
            shortcut: &dyn Fn(Command) -> (Option<Hotkey>, bool),
            made: &mut Vec<(Command, Retained<NSMenuItem>)>,
        ) {
            for row in rows {
                match row {
                    Row::Separator => into.addItem(&NSMenuItem::separatorItem(mtm)),
                    Row::Submenu { title, rows } => {
                        // SAFETY: an item that only holds a menu needs no action.
                        let holder = unsafe {
                            NSMenuItem::initWithTitle_action_keyEquivalent(mtm.alloc(), &text(title), None, &text(""))
                        };
                        let inner = NSMenu::new(mtm);
                        inner.setAutoenablesItems(false);
                        fill(&inner, rows, mtm, target, shortcut, made);
                        holder.setSubmenu(Some(&inner));
                        into.addItem(&holder);
                    }
                    Row::Item { title, command } => {
                        let (hotkey, listed) = shortcut(*command);
                        let (title, key, mask) = if *command == Command::Quit {
                            (title.to_string(), "q".to_string(), NSEventModifierFlags::Command)
                        } else if listed {
                            with_shortcut(title, hotkey)
                        } else {
                            (title.to_string(), String::new(), NSEventModifierFlags::empty())
                        };
                        // SAFETY: `pick:` is a method of `Target`.
                        let entry = unsafe {
                            NSMenuItem::initWithTitle_action_keyEquivalent(
                                mtm.alloc(),
                                &text(&title),
                                Some(sel!(pick:)),
                                &text(&key),
                            )
                        };
                        entry.setKeyEquivalentModifierMask(mask);
                        entry.setTag(command.tag());
                        // SAFETY: the target outlives the menu: both live as long as the
                        // status item.
                        unsafe { entry.setTarget(Some(target)) };
                        into.addItem(&entry);
                        made.push((*command, entry));
                    }
                }
            }
        }
        fill(&menu, &plan(dictation.is_some(), region.is_some()), mtm, &target, &shortcut, &mut made);
        let entry = |command: Command| -> Option<Retained<NSMenuItem>> {
            made.iter().find(|(made, _)| *made == command).map(|(_, item)| item.clone())
        };
        let toggle = entry(Command::Toggle).expect("the plan has the window");
        let dropdown = entry(Command::ToggleDropdown).expect("the plan has the drop down");
        let fullscreen = entry(Command::ToggleFullscreen).expect("the plan has full screen");
        let rail = entry(Command::ToggleRail).expect("the plan has the rail");
        let dictate = entry(Command::Dictate);

        let plain = mark_image(false);
        let marked = mark_image(true);
        if let Some(button) = item.button(mtm) {
            button.setImage(Some(&plain));
            // SAFETY: `clicked:` is a method of `Target`.
            unsafe {
                button.setTarget(Some(&target));
                button.setAction(Some(sel!(clicked:)));
            }
            button.sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp);
        }
        let ivars = target.ivars();
        let _ = ivars.item.set(item.clone());
        let _ = ivars.menu.set(menu);

        StatusItem {
            item,
            _target: target,
            toggle,
            dropdown,
            fullscreen,
            rail,
            dictate,
            plain,
            marked,
            asking: Cell::new(false),
        }
    }

    /// What the menu says about the window: shown or not, dropping down or not.
    pub fn show_state(
        &self,
        shown: bool,
        dropdown: bool,
        fullscreen: bool,
        rail: bool,
        hotkey: Option<Hotkey>,
    ) {
        let verb = if shown { tr!("Hide Cursio") } else { tr!("Show Cursio") };
        let suffix = match hotkey {
            Some(hotkey) if hotkey.menu_key().is_none() => format!("  {}", hotkey.describe()),
            _ => String::new(),
        };
        self.toggle.setTitle(&text(&format!("{verb}{suffix}")));
        let mark = |on: bool| if on { NSControlStateValueOn } else { NSControlStateValueOff };
        self.dropdown.setState(mark(dropdown));
        self.fullscreen.setState(mark(fullscreen));
        self.rail.setState(mark(rail));
    }

    /// What a plain click on the icon opens, as the config says.
    pub fn show_click(&self, setting: MenubarClick) {
        self._target.ivars().setting.set(setting);
    }

    /// What the menu says about dictation: it can be started, or ended. While it listens, a plain click of the bar's kind ends it.
    pub fn show_listening(&self, listening: bool, shortcut: Option<Hotkey>) {
        self._target.ivars().listening.set(listening);
        if let Some(dictate) = &self.dictate {
            let (title, ..) = with_shortcut(if listening { tr!("Stop Dictating") } else { tr!("Dictate") }, shortcut);
            dictate.setTitle(&text(&title));
        }
    }

    /// Puts a dot on the icon when something asks to be looked at.
    pub fn set_attention(&self, attention: bool, mtm: MainThreadMarker) {
        if self.asking.replace(attention) == attention {
            return;
        }
        if let Some(button) = self.item.button(mtm) {
            button.setImage(Some(if attention { &self.marked } else { &self.plain }));
        }
    }

    /// How many agents ask for the user, beside the icon: for a window that comes over full-screen apps, where there is no Dock icon
    /// to carry the number. None takes it away.
    pub fn set_count(&self, count: Option<usize>, mtm: MainThreadMarker) {
        if let Some(button) = self.item.button(mtm) {
            button.setTitle(&text(&count.map(|count| format!(" {count}")).unwrap_or_default()));
        }
    }
}

impl Drop for StatusItem {
    fn drop(&mut self) {
        NSStatusBar::systemStatusBar().removeStatusItem(&self.item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(rows: &[Row]) -> Vec<&'static str> {
        rows.iter()
            .filter_map(|row| match row {
                Row::Item { title, .. } | Row::Submenu { title, .. } => Some(*title),
                Row::Separator => None,
            })
            .collect()
    }

    #[test]
    fn the_list_has_what_is_wanted_every_day_and_the_rest_is_behind_more() {
        let all = plan(true, true);
        assert_eq!(
            titles(&all),
            [
                "Quick Entry\u{2026}",
                "Show Cursio",
                "New Tab",
                "Answer Agents",
                "Go to the Next Agent That Waits for You",
                "More",
                "Settings\u{2026}",
                "Quit Cursio"
            ]
        );
        let Some(Row::Submenu { rows, .. }) = all.iter().find(|row| matches!(row, Row::Submenu { .. })) else {
            panic!("no More");
        };
        assert_eq!(
            titles(rows),
            ["Dictate", "Point at the screen", "Agent Rail", "Drop Down From the Top", "Over Full-Screen Apps"]
        );
        // What is not on is not there.
        let some = plan(false, false);
        let Some(Row::Submenu { rows, .. }) = some.iter().find(|row| matches!(row, Row::Submenu { .. })) else {
            panic!("no More");
        };
        assert_eq!(titles(rows), ["Agent Rail", "Drop Down From the Top", "Over Full-Screen Apps"]);
        assert!(!matches!(rows.first(), Some(Row::Separator)), "no line at the top of More");
    }

    fn plain() -> Held {
        Held::default()
    }

    #[test]
    fn a_plain_left_click_opens_the_bar_and_a_right_click_the_menu() {
        assert_eq!(click_of(Button::Left, plain(), MenubarClick::Bar, false), Click::Bar);
        assert_eq!(click_of(Button::Right, plain(), MenubarClick::Bar, false), Click::Menu);
        // The system's own right click is the menu too, where there is no right button.
        assert_eq!(click_of(Button::Left, Held { control: true, ..plain() }, MenubarClick::Bar, false), Click::Menu);
    }

    #[test]
    fn option_shows_or_hides_the_window_with_either_button_and_whatever_the_setting_says() {
        let option = Held { option: true, ..plain() };
        for button in [Button::Left, Button::Right] {
            for setting in [MenubarClick::Bar, MenubarClick::Menu] {
                for listening in [false, true] {
                    assert_eq!(click_of(button, option, setting, listening), Click::ToggleWindow, "{button:?} {setting:?} {listening}");
                }
            }
        }
        // Option wins over Control, as it did when it was the only key the click looked at.
        assert_eq!(click_of(Button::Left, Held { option: true, control: true, other: false }, MenubarClick::Bar, false), Click::ToggleWindow);
    }

    #[test]
    fn with_the_setting_on_menu_both_clicks_open_the_menu_as_before() {
        assert_eq!(click_of(Button::Left, plain(), MenubarClick::Menu, false), Click::Menu);
        assert_eq!(click_of(Button::Right, plain(), MenubarClick::Menu, false), Click::Menu);
        // The menu has its own Dictate row, which says Stop Dictating while the microphone is open: the click does not take it away.
        assert_eq!(click_of(Button::Left, plain(), MenubarClick::Menu, true), Click::Menu);
    }

    #[test]
    fn while_dictation_listens_a_plain_click_of_the_bar_closes_the_microphone_and_the_right_click_is_still_the_menu() {
        assert_eq!(click_of(Button::Left, plain(), MenubarClick::Bar, true), Click::StopDictation);
        assert_eq!(click_of(Button::Right, plain(), MenubarClick::Bar, true), Click::Menu);
        assert_eq!(click_of(Button::Left, Held { control: true, ..plain() }, MenubarClick::Bar, true), Click::Menu);
    }

    #[test]
    fn a_click_with_shift_or_command_is_not_a_plain_one_and_is_the_menu() {
        let other = Held { other: true, ..plain() };
        assert_eq!(click_of(Button::Left, other, MenubarClick::Bar, false), Click::Menu);
        assert_eq!(click_of(Button::Left, other, MenubarClick::Bar, true), Click::Menu);
    }

    #[test]
    fn nothing_is_in_the_list_twice() {
        fn commands(rows: &[Row], into: &mut Vec<isize>) {
            for row in rows {
                match row {
                    Row::Item { command, .. } => into.push(command.tag()),
                    Row::Submenu { rows, .. } => commands(rows, into),
                    Row::Separator => {}
                }
            }
        }
        let mut seen = Vec::new();
        commands(&plan(true, true), &mut seen);
        let mut sorted = seen.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), seen.len());
    }

    /// The pebble is a table that was pasted in: its eyes are well inside it, its dot is clear of it, and all of it is on the canvas.
    #[test]
    fn the_mark_has_its_eyes_in_the_pebble_and_its_dot_clear_of_it() {
        let edges = || (0..MARK_BODY.len()).map(|i| (MARK_BODY[i], MARK_BODY[(i + 1) % MARK_BODY.len()]));
        let inside = |point: (f64, f64)| {
            // An even number of edges to its right is outside.
            edges().filter(|&(a, b)| (a.1 > point.1) != (b.1 > point.1) && point.0 < a.0 + (point.1 - a.1) / (b.1 - a.1) * (b.0 - a.0)).count() % 2 == 1
        };
        let distance = |point: (f64, f64)| {
            edges()
                .map(|(a, b)| {
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let t = (((point.0 - a.0) * dx + (point.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                    (point.0 - (a.0 + t * dx)).hypot(point.1 - (a.1 + t * dy))
                })
                .fold(f64::MAX, f64::min)
        };
        assert!(MARK_BODY.iter().all(|&(x, y)| (0.0..=18.0).contains(&x) && (0.0..=18.0).contains(&y)));
        for &(x, y, length, width, lean) in &MARK_EYES {
            let (sin, cos) = lean.to_radians().sin_cos();
            let reach = (length - width) / 2.0;
            // The middles of both round ends and of both sides.
            for (across, along) in [(0.0, reach), (0.0, -reach), (width / 2.0, 0.0), (-width / 2.0, 0.0)] {
                let point = (x + across * cos + along * sin, y - across * sin + along * cos);
                assert!(inside(point) && distance(point) > 1.0, "an eye reaches {point:?}, too near the pebble's edge");
            }
        }
        assert!(!inside(MARK_DOT) && distance(MARK_DOT) >= MARK_DOT_RADIUS + MARK_CLEARANCE - 0.1, "the dot bites into the pebble");
    }

    /// The pebble's eyes lean as the creature's do (`build173_mascot_matte_everywhere`): the matte pair's eyes lean 8 degrees to the LEFT (`lean` of the two
    /// looks in `chat_ui/mascot/tables.rs`). `pill` leans its long side to the right for a positive number, so here that is -8. It was +15.5 from the day the
    /// pebble was made (2026-10-20), which leaned the eyes the other way from the icon's own, which lean to the left.
    #[test]
    fn the_pebbles_eyes_lean_to_the_left_by_8_degrees_as_the_creatures_do() {
        for &(_, _, length, width, lean) in &MARK_EYES {
            assert_eq!(lean, -8.0, "the long side of an eye leans 8 degrees to the left");
            assert!(length > width, "an eye is a pill");
        }
        // The top end of an eye's long side is left of its foot, so in the picture an eye is `\`, as the icon's are: `pill` puts the end that is
        // `along` from the middle `along * sin(lean)` to the right of it.
        let (_, _, length, width, lean) = MARK_EYES[0];
        let reach = (length - width) / 2.0;
        let (top, foot) = (reach * lean.to_radians().sin(), -reach * lean.to_radians().sin());
        assert!(top < foot, "the top of an eye is left of its foot: {top} against {foot}");
    }
}
