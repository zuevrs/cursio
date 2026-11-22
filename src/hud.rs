//! The small pill on the screen that says Cursio is listening, and what it has
//! heard. It is a panel of its own, made of the system's glass, that never
//! takes the keyboard or the mouse: dictation goes on while the user is in
//! another app, with Cursio's window away.

use crate::dictation::Caption;

/// What the panel shows for a caption: the words, whether they are the
/// system's own muted line, and the colour of the dot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub text: String,
    pub muted: bool,
    pub dot: Dot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dot {
    /// Recording.
    Red,
    /// Finishing.
    Orange,
    /// Done.
    Green,
    /// A word about something else.
    Blue,
}

/// How a caption looks.
pub fn look(caption: &Caption) -> Look {
    match caption {
        Caption::Listening(words) if words.trim().is_empty() => Look {
            text: tr!("Listening…").to_string(),
            muted: true,
            dot: Dot::Red,
        },
        Caption::Listening(words) => Look { text: words.clone(), muted: false, dot: Dot::Red },
        Caption::Finishing(words) if words.trim().is_empty() => Look {
            text: "…".to_string(),
            muted: true,
            dot: Dot::Orange,
        },
        Caption::Finishing(words) => Look { text: words.clone(), muted: false, dot: Dot::Orange },
        Caption::Typed(words) => Look { text: words.clone(), muted: false, dot: Dot::Green },
        Caption::Failed(why) => Look { text: why.clone(), muted: true, dot: Dot::Orange },
        Caption::Notice(words) => Look { text: words.clone(), muted: true, dot: Dot::Blue },
    }
}

#[cfg(target_os = "macos")]
pub use panel::Hud;

#[cfg(target_os = "macos")]
mod panel {
    use super::{Dot, look};
    use crate::dictation::Caption;
    use objc2::rc::Retained;
    use objc2::runtime::AnyClass;
    use objc2::{MainThreadMarker, msg_send};
    use objc2_app_kit::{
        NSAutoresizingMaskOptions, NSBackingStoreType, NSColor, NSFont, NSGlassEffectView,
        NSGlassEffectViewStyle, NSLineBreakMode, NSPanel, NSTextField, NSView,
        NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState,
        NSVisualEffectView, NSWindowCollectionBehavior, NSWindowStyleMask,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use std::cell::Cell;

    const HEIGHT: f64 = 44.0;
    const SIDE: f64 = 18.0;
    const DOT: f64 = 14.0;
    const GAP: f64 = 8.0;
    const MIN_TEXT: f64 = 90.0;
    const MAX_TEXT: f64 = 520.0;
    /// Above the Dock, which is where the system's own prompts of this sort
    /// sit.
    const LIFT: f64 = 88.0;
    /// NSStatusWindowLevel: over ordinary windows and the Dock.
    const LEVEL: isize = 25;

    pub struct Hud {
        panel: Retained<NSPanel>,
        dot: Retained<NSTextField>,
        label: Retained<NSTextField>,
        listening: Cell<bool>,
    }

    fn text(string: &str) -> Retained<NSString> {
        NSString::from_str(string)
    }

    fn round(view: &NSView, radius: f64) {
        // SAFETY: a layer-backed view's layer is a CALayer, which has these.
        unsafe {
            let _: () = msg_send![view, setWantsLayer: true];
            let layer: *mut objc2::runtime::AnyObject = msg_send![view, layer];
            if !layer.is_null() {
                let _: () = msg_send![layer, setCornerRadius: radius];
                let _: () = msg_send![layer, setMasksToBounds: true];
            }
        }
    }

    impl Hud {
        pub fn new(mtm: MainThreadMarker) -> Hud {
            let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(220.0, HEIGHT));
            // SAFETY: the usual way to make a panel; it is kept alive by
            // being owned here, and not freed when closed.
            let panel = unsafe {
                let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
                    mtm.alloc(),
                    rect,
                    NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
                    NSBackingStoreType::Buffered,
                    false,
                );
                panel.setReleasedWhenClosed(false);
                panel
            };
            panel.setOpaque(false);
            panel.setBackgroundColor(Some(&NSColor::clearColor()));
            panel.setHasShadow(true);
            // Floating sets the level, and the level that is wanted comes after.
            panel.setFloatingPanel(true);
            panel.setLevel(LEVEL);
            panel.setIgnoresMouseEvents(true);
            panel.setHidesOnDeactivate(false);
            panel.setCanHide(false);
            panel.setBecomesKeyOnlyIfNeeded(true);
            panel.setCollectionBehavior(
                NSWindowCollectionBehavior::CanJoinAllSpaces
                    | NSWindowCollectionBehavior::FullScreenAuxiliary
                    | NSWindowCollectionBehavior::Stationary
                    | NSWindowCollectionBehavior::IgnoresCycle,
            );

            let content = NSView::initWithFrame(mtm.alloc(), rect);
            let dot = NSTextField::labelWithString(&text("●"), mtm);
            dot.setFont(Some(&NSFont::systemFontOfSize(DOT)));
            let label = NSTextField::labelWithString(&text(""), mtm);
            label.setFont(Some(&NSFont::systemFontOfSize_weight(15.0, 0.23)));
            label.setLineBreakMode(NSLineBreakMode::ByTruncatingHead);
            content.addSubview(&dot);
            content.addSubview(&label);

            // The glass of the system when it has it; a blur when it has not.
            let frame = NSRect::new(NSPoint::new(0.0, 0.0), rect.size);
            if AnyClass::get(c"NSGlassEffectView").is_some() {
                let glass = NSGlassEffectView::initWithFrame(mtm.alloc(), frame);
                glass.setStyle(NSGlassEffectViewStyle::Regular);
                glass.setContentView(Some(&content));
                // SAFETY: a property of the glass view.
                unsafe {
                    let _: () = msg_send![&*glass, setCornerRadius: HEIGHT / 2.0];
                }
                glass.setAutoresizingMask(
                    NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
                );
                panel.setContentView(Some(&glass));
            } else {
                let blur = NSVisualEffectView::initWithFrame(mtm.alloc(), frame);
                blur.setMaterial(NSVisualEffectMaterial::HUDWindow);
                blur.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
                blur.setState(NSVisualEffectState::Active);
                blur.addSubview(&content);
                round(&blur, HEIGHT / 2.0);
                panel.setContentView(Some(&blur));
            }
            Hud { panel, dot, label, listening: Cell::new(false) }
        }

        /// Shows what the caption says, in the middle of the bottom of the
        /// screen the pointer is on.
        pub fn show(&self, caption: &Caption) {
            let look = look(caption);
            self.listening.set(matches!(caption, Caption::Listening(_)));
            self.label.setStringValue(&text(&look.text));
            let ink = if look.muted { NSColor::secondaryLabelColor() } else { NSColor::labelColor() };
            self.label.setTextColor(Some(&ink));
            let colour = match look.dot {
                Dot::Red => NSColor::systemRedColor(),
                Dot::Orange => NSColor::systemOrangeColor(),
                Dot::Green => NSColor::systemGreenColor(),
                Dot::Blue => NSColor::systemBlueColor(),
            };
            self.dot.setTextColor(Some(&colour));
            self.dot.setAlphaValue(1.0);

            let wanted = self.label.sizeThatFits(NSSize::new(MAX_TEXT, HEIGHT));
            let width = wanted.width.clamp(MIN_TEXT, MAX_TEXT).ceil();
            let whole = SIDE + DOT + GAP + width + SIDE;
            let line = wanted.height.ceil().max(18.0);
            self.dot.setFrame(NSRect::new(
                NSPoint::new(SIDE, (HEIGHT - 20.0) / 2.0),
                NSSize::new(DOT + 2.0, 20.0),
            ));
            self.label.setFrame(NSRect::new(
                NSPoint::new(SIDE + DOT + GAP, (HEIGHT - line) / 2.0),
                NSSize::new(width, line),
            ));
            let place = crate::macos::usable_area_at_pointer().map_or(
                NSPoint::new(100.0, 100.0),
                |(area, _)| NSPoint::new(area.x + (area.w - whole) / 2.0, area.y + LIFT),
            );
            self.panel
                .setFrame_display(NSRect::new(place, NSSize::new(whole, HEIGHT)), true);
            self.panel.orderFrontRegardless();
        }

        /// The dot breathes with the voice, while it is listening.
        pub fn level(&self, level: f32) {
            if self.listening.get() {
                self.dot.setAlphaValue(0.35 + 0.65 * f64::from(level.clamp(0.0, 1.0)));
            }
        }

        pub fn hide(&self) {
            self.panel.orderOut(None);
        }
    }
}

/// Where the pill is not drawn at all.
#[cfg(not(target_os = "macos"))]
#[cfg(unix)]
pub struct Hud;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_line_says_it_is_listening_and_words_say_themselves() {
        let waiting = look(&Caption::Listening(String::new()));
        assert_eq!(waiting.text, "Listening…");
        assert!(waiting.muted);
        assert_eq!(waiting.dot, Dot::Red);

        let heard = look(&Caption::Listening("fix the build".into()));
        assert_eq!(heard.text, "fix the build");
        assert!(!heard.muted);

        assert_eq!(look(&Caption::Finishing("fix".into())).dot, Dot::Orange);
        assert_eq!(look(&Caption::Typed("fix".into())).dot, Dot::Green);
        let failed = look(&Caption::Failed("The microphone is off".into()));
        assert_eq!(failed.text, "The microphone is off");
        assert!(failed.muted);
    }
}
