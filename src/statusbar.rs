//! The icon in the menu bar. A click shows or hides the window; a right click
//! (or a click with control held) opens a small menu.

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

struct Ivars {
    item: OnceCell<Retained<NSStatusItem>>,
    menu: OnceCell<Retained<NSMenu>>,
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
            let secondary = event.is_some_and(|event| {
                matches!(
                    event.r#type(),
                    NSEventType::RightMouseDown | NSEventType::RightMouseUp
                ) || event.modifierFlags().contains(NSEventModifierFlags::Control)
            });
            if !secondary {
                summon::send(Command::Toggle);
                return;
            }
            let ivars = self.ivars();
            if let (Some(item), Some(menu)) = (ivars.item.get(), ivars.menu.get()) {
                // A menu on the item opens on a click; it is taken off again
                // so that the next plain click only toggles.
                item.setMenu(Some(menu));
                if let Some(button) = item.button(mtm) {
                    // SAFETY: the button is live, and this runs on the main
                    // thread, in a click handler.
                    unsafe { button.performClick(None) };
                }
                item.setMenu(None);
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

impl StatusItem {
    /// `problems` are things to tell at the top of the menu: the shortcuts
    /// that could not be had. `dictation` is whether to offer dictation, with
    /// its shortcut when it has one; `inbox` is the shortcut that brings the
    /// card of the agent that wants the user most; `region`, whether to offer
    /// drawing a frame round something on the screen, with its shortcut.
    pub fn new(
        hotkey: Option<Hotkey>,
        dictation: Option<Option<Hotkey>>,
        inbox: Option<Hotkey>,
        region: Option<Option<Hotkey>>,
        problems: &[String],
        mtm: MainThreadMarker,
    ) -> StatusItem {
        let target = Target::new();
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(-1.0);

        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        let add = |title: &str, command: Command, key: &str, mask: NSEventModifierFlags| {
            // SAFETY: `pick:` is a method of `Target`.
            let entry = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    mtm.alloc(),
                    &text(title),
                    Some(sel!(pick:)),
                    &text(key),
                )
            };
            entry.setKeyEquivalentModifierMask(mask);
            entry.setTag(command.tag());
            // SAFETY: the target outlives the menu: both live as long as the
            // status item.
            unsafe { entry.setTarget(Some(&target)) };
            menu.addItem(&entry);
            entry
        };
        let none = NSEventModifierFlags::empty();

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

        let (title, key, mask) = with_shortcut("Show Cursio", hotkey);
        let toggle = add(&title, Command::Toggle, &key, mask);
        add("New Tab", Command::NewTab, "", none);
        let dictate = dictation.map(|shortcut| {
            let (title, key, mask) = with_shortcut("Dictate", shortcut);
            add(&title, Command::Dictate, &key, mask)
        });
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        let dropdown = add("Drop Down From the Top", Command::ToggleDropdown, "", none);
        let fullscreen = add("Over Full-Screen Apps", Command::ToggleFullscreen, "", none);
        let (title, key, mask) = with_shortcut("Answer Agents", inbox);
        add(&title, Command::Inbox, &key, mask);
        if let Some(shortcut) = region {
            let (title, key, mask) = with_shortcut("Point at the Screen", shortcut);
            add(&title, Command::PointAtScreen, &key, mask);
        }
        let rail = add("Agent Rail", Command::ToggleRail, "", none);
        add("Settings…", Command::Settings, "", none);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        add("Quit Cursio", Command::Quit, "q", NSEventModifierFlags::Command);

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

    /// What the menu says about dictation: it can be started, or ended.
    pub fn show_listening(&self, listening: bool, shortcut: Option<Hotkey>) {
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
}

impl Drop for StatusItem {
    fn drop(&mut self) {
        NSStatusBar::systemStatusBar().removeStatusItem(&self.item);
    }
}
