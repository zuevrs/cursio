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
    NSImage, NSLineCapStyle, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem,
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

/// The mark: a C, and the cursor of a prompt in its mouth, drawn as the app's
/// icon draws them, in black. The system tints a template image to suit the
/// menu bar. With `mark`, a dot sits in the corner the C leaves free: the way
/// to say that something waits, that does not depend on how the menu bar is
/// coloured (a tint is not honoured there: it came out black).
fn draw_mark(mark: bool) {
    // On a canvas of 18 points: the middle of the C's stroke is a circle, open
    // to the right by `MOUTH` degrees above and below the level of its centre.
    const CENTRE: (f64, f64) = (8.0, 9.0);
    const RADIUS: f64 = 5.4;
    const WIDTH: f64 = 2.3;
    const MOUTH: f64 = 45.0;
    // The cursor, where the C opens: left, bottom, width and height.
    const CURSOR: (f64, f64, f64, f64) = (10.0, 7.1, 2.0, 3.8);
    // The dot: centre and radius, in the same points, and the clearance the C gives it.
    const DOT: (f64, f64) = (15.3, 2.7);
    const DOT_RADIUS: f64 = 2.3;
    const CLEARANCE: f64 = 0.7;
    NSColor::blackColor().set();
    let context = NSGraphicsContext::currentContext();
    let compose = |operation: NSCompositingOperation| {
        if let Some(context) = &context {
            context.setCompositingOperation(operation);
        }
    };
    let letter = NSBezierPath::bezierPath();
    // Anticlockwise from the upper end of the mouth, round the left, to the lower.
    letter.appendBezierPathWithArcWithCenter_radius_startAngle_endAngle_clockwise(
        NSPoint::new(CENTRE.0, CENTRE.1),
        RADIUS,
        MOUTH,
        360.0 - MOUTH,
        false,
    );
    letter.setLineCapStyle(NSLineCapStyle::Round);
    letter.setLineWidth(WIDTH);
    compose(NSCompositingOperation::SourceOver);
    letter.stroke();
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
        NSRect::new(NSPoint::new(CURSOR.0, CURSOR.1), NSSize::new(CURSOR.2, CURSOR.3)),
        0.5,
        0.5,
    )
    .fill();
    if mark {
        let disc = |radius: f64| {
            NSBezierPath::bezierPathWithOvalInRect(NSRect::new(
                NSPoint::new(DOT.0 - radius, DOT.1 - radius),
                NSSize::new(2.0 * radius, 2.0 * radius),
            ))
        };
        compose(NSCompositingOperation::Clear);
        disc(DOT_RADIUS + CLEARANCE).fill();
        compose(NSCompositingOperation::SourceOver);
        disc(DOT_RADIUS).fill();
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
        more.push(Row::Item { title: "Dictate", command: Command::Dictate });
    }
    if region {
        more.push(Row::Item { title: "Point at the Screen", command: Command::PointAtScreen });
    }
    if !more.is_empty() {
        more.push(Row::Separator);
    }
    more.push(Row::Item { title: "Agent Rail", command: Command::ToggleRail });
    more.push(Row::Item { title: "Drop Down From the Top", command: Command::ToggleDropdown });
    more.push(Row::Item { title: "Over Full-Screen Apps", command: Command::ToggleFullscreen });
    vec![
        Row::Item { title: "Quick Entry\u{2026}", command: Command::QuickEntry },
        Row::Item { title: "Show Cursio", command: Command::Toggle },
        Row::Item { title: "New Tab", command: Command::NewTab },
        Row::Item { title: "Answer Agents", command: Command::Inbox },
        Row::Item { title: "Go to the Next Agent That Waits for You", command: Command::NextWaiting },
        Row::Separator,
        Row::Submenu { title: "More", rows: more },
        Row::Item { title: "Settings\u{2026}", command: Command::Settings },
        Row::Separator,
        Row::Item { title: "Quit Cursio", command: Command::Quit },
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
        let verb = if shown { "Hide Cursio" } else { "Show Cursio" };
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
            let (title, ..) = with_shortcut(if listening { "Stop Dictating" } else { "Dictate" }, shortcut);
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
            ["Dictate", "Point at the Screen", "Agent Rail", "Drop Down From the Top", "Over Full-Screen Apps"]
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
}
