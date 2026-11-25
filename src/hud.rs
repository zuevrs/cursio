//! The small pill on the screen that says Cursio is listening, and what it has
//! heard. It is a panel of its own, made of the system's glass, that never
//! takes the keyboard or the mouse: dictation goes on while the user is in
//! another app, with Cursio's window away.

use crate::dictation::Caption;
use std::time::Duration;

/// What the panel shows for a caption: the words, whether they are the
/// system's own muted line, and the colour of the dot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub text: String,
    pub muted: bool,
    pub dot: Dot,
    /// Whether the dot breathes: it does while the microphone is open (`glow`).
    pub breathes: bool,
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

/// How long the dot of a pill that is listening takes to dim and to brighten once while the microphone is open and nothing is said: a second each way, which is how often
/// the recording icon of the editor this follows changes colour (it goes on for as long as the microphone is open).
pub const BREATH: Duration = Duration::from_millis(2000);

/// The dimmest the dot goes while the microphone is open: what the voice's level has always made of silence.
pub const DIM: f64 = 0.35;

/// How bright the dot is, from `DIM` to 1, when the microphone has been open for `elapsed`, hears `level` (0 to 1) and `breathes`. The voice makes it brighter; the breath
/// makes it swell and fade by itself, so that a microphone that is open and hears nothing is still seen to be open, and it never takes brightness from the voice. A dot
/// that may not move (reduced motion, a scripted run) follows the voice alone.
pub fn glow(elapsed: Duration, level: f32, breathes: bool) -> f64 {
    let voice = DIM + (1.0 - DIM) * f64::from(level.clamp(0.0, 1.0));
    if !breathes {
        return voice;
    }
    // A raised cosine over one breath: the dimmest at its start and at its end and the brightest half way, so that one breath runs into the next with no corner.
    let turn = (elapsed.as_secs_f64() / BREATH.as_secs_f64()).fract();
    let swell = 0.5 - 0.5 * (std::f64::consts::TAU * turn).cos();
    voice.max(DIM + (1.0 - DIM) * swell)
}

/// How many steps one breath is cut into for the system to animate: the dot's brightness at each, joined by straight lines, which at steps of 50 ms is the curve to the eye.
pub const BREATH_STEPS: u32 = 40;

/// The dot's brightness at each step of one breath, from its start to its end, for a voice at `level`: what `glow` says at that moment of the breath. The first and the last are the same, so
/// that an animation that repeats them has no corner. The system is handed them once and draws the dot at every frame by itself, in place of a call for each (`Hud::breathe`).
pub fn breath_frames(level: f32) -> Vec<f64> {
    (0..=BREATH_STEPS).map(|step| glow(BREATH * step / BREATH_STEPS, level, true)).collect()
}

/// How far into its breath the dot is when the microphone has been open for `elapsed`, in seconds: an animation that is put on starts from here, so that one put on again because the voice
/// changed goes on from where the dot was and not from the start of a breath.
pub fn breath_offset(elapsed: Duration) -> f64 {
    elapsed.as_secs_f64() % BREATH.as_secs_f64()
}

/// How a caption looks.
pub fn look(caption: &Caption) -> Look {
    match caption {
        Caption::Listening(words) if words.trim().is_empty() => Look {
            text: tr!("Listening…").to_string(),
            muted: true,
            dot: Dot::Red,
            breathes: true,
        },
        Caption::Listening(words) => Look { text: words.clone(), muted: false, dot: Dot::Red, breathes: true },
        Caption::Finishing(words) if words.trim().is_empty() => Look {
            text: "…".to_string(),
            muted: true,
            dot: Dot::Orange,
            breathes: false,
        },
        Caption::Finishing(words) => Look { text: words.clone(), muted: false, dot: Dot::Orange, breathes: false },
        Caption::Typed(words) => Look { text: words.clone(), muted: false, dot: Dot::Green, breathes: false },
        Caption::Failed(why) => Look { text: why.clone(), muted: true, dot: Dot::Orange, breathes: false },
        Caption::Notice(words) => Look { text: words.clone(), muted: true, dot: Dot::Blue, breathes: false },
    }
}

#[cfg(target_os = "macos")]
pub use panel::Hud;

#[cfg(target_os = "macos")]
mod panel {
    use super::{BREATH, Dot, breath_frames, breath_offset, glow, look};
    use crate::dictation::Caption;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2::{MainThreadMarker, msg_send};
    use objc2_app_kit::{
        NSAutoresizingMaskOptions, NSBackingStoreType, NSColor, NSFont, NSGlassEffectView,
        NSGlassEffectViewStyle, NSLineBreakMode, NSPanel, NSTextField, NSView,
        NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState,
        NSVisualEffectView, NSWindowCollectionBehavior, NSWindowStyleMask,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use std::cell::Cell;
    use std::time::Instant;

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
    /// What the breath on the dot's layer is called, so that a new one takes the place of the old.
    const BREATH_KEY: &str = "breath";
    /// How far the voice has to move from the level a breath was made for before the breath is made again: the breath is the brighter of the swell and the voice, so a new level is a new shape.
    const LEVEL_STEP: f32 = 0.04;

    pub struct Hud {
        panel: Retained<NSPanel>,
        dot: Retained<NSTextField>,
        label: Retained<NSTextField>,
        /// When the microphone opened, while the pill is listening: the dot's breath counts from it. None for every other caption.
        since: Cell<Option<Instant>>,
        /// The last level of the voice, for the moments between two reports of it.
        last_level: Cell<f32>,
        /// The level that the breath now on the dot's layer was made for: none where no breath runs (a caption that is not listening, a dot that may not move, a layer that is not there).
        breathing: Cell<Option<f32>>,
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
            // The breath of the dot is an animation of its layer (`breathe`), and a view has one only when it is asked to have it.
            dot.setWantsLayer(true);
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
            Hud { panel, dot, label, since: Cell::new(None), last_level: Cell::new(0.0), breathing: Cell::new(None) }
        }

        /// Shows what the caption says, in the middle of the bottom of the
        /// screen the pointer is on.
        pub fn show(&self, caption: &Caption) {
            let look = look(caption);
            // The breath counts from the moment the microphone opens and goes on through the words that come, so that a word heard does not start it over.
            if look.breathes {
                if self.since.get().is_none() {
                    self.since.set(Some(Instant::now()));
                }
            } else {
                self.since.set(None);
                self.last_level.set(0.0);
            }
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
            self.dot.setAlphaValue(self.brightness());
            self.breathe();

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

        /// How bright the dot is now: full for a caption that is not listening, and the breath and the voice together for one that is.
        fn brightness(&self) -> f64 {
            match self.since.get() {
                Some(since) => glow(since.elapsed(), self.last_level.get(), crate::widgets::moves()),
                None => 1.0,
            }
        }

        /// The voice reports its level about fifteen times a second: the dot is brighter for it, and goes on breathing between the words. A breath that the system is running is made again only
        /// when the voice has moved enough to change its shape; a dot that has none follows the voice at each report.
        pub fn level(&self, level: f32) {
            if self.since.get().is_none() {
                return;
            }
            self.last_level.set(level);
            match self.breathing.get() {
                Some(made_for) if (level - made_for).abs() < LEVEL_STEP => {}
                Some(_) => self.breathe(),
                None => self.dot.setAlphaValue(self.brightness()),
            }
        }

        pub fn hide(&self) {
            self.since.set(None);
            self.last_level.set(0.0);
            self.stop_breath();
            self.panel.orderOut(None);
        }

        /// Puts the dot's breath on its layer as ONE animation that the system runs at every frame by itself (`breath_frames`, repeating, from where the breath is now), in place of a call for each
        /// frame that would be as slow as the voice's reports; or takes it away, where the caption is not listening or the dot may not move. Where the layer or the classes are not there the dot
        /// follows the voice at each report, as it did.
        fn breathe(&self) {
            let Some(since) = self.since.get().filter(|_| crate::widgets::moves()) else {
                return self.stop_breath();
            };
            let (Some(animations), Some(numbers), Some(lists)) =
                (AnyClass::get(c"CAKeyframeAnimation"), AnyClass::get(c"NSNumber"), AnyClass::get(c"NSMutableArray"))
            else {
                return self.stop_breath();
            };
            let level = self.last_level.get();
            let frames = breath_frames(level);
            // SAFETY: a layer-backed view's layer is a CALayer, and these are the calls of QuartzCore (which AppKit has loaded) with the types that its headers give them: `values` an array of
            // numbers, the times in seconds (`double`), `repeatCount` a `float`. The objects made here are autoreleased and used within this call; the layer keeps the animation.
            unsafe {
                let layer: *mut AnyObject = msg_send![&*self.dot, layer];
                if layer.is_null() {
                    return self.stop_breath();
                }
                let list: *mut AnyObject = msg_send![lists, arrayWithCapacity: frames.len()];
                for frame in &frames {
                    let number: *mut AnyObject = msg_send![numbers, numberWithDouble: *frame];
                    let _: () = msg_send![list, addObject: number];
                }
                let animation: *mut AnyObject = msg_send![animations, animationWithKeyPath: &*text("opacity")];
                let _: () = msg_send![animation, setValues: list];
                let _: () = msg_send![animation, setDuration: BREATH.as_secs_f64()];
                let _: () = msg_send![animation, setRepeatCount: f32::INFINITY];
                let _: () = msg_send![animation, setTimeOffset: breath_offset(since.elapsed())];
                let _: () = msg_send![layer, addAnimation: animation, forKey: &*text(BREATH_KEY)];
            }
            self.breathing.set(Some(level));
        }

        /// Takes the breath off the dot's layer, if one is on it.
        fn stop_breath(&self) {
            if self.breathing.take().is_none() {
                return;
            }
            // SAFETY: a layer-backed view's layer is a CALayer, which has `removeAnimationForKey:`.
            unsafe {
                let layer: *mut AnyObject = msg_send![&*self.dot, layer];
                if !layer.is_null() {
                    let _: () = msg_send![layer, removeAnimationForKey: &*text(BREATH_KEY)];
                }
            }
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

    /// The pill breathes while the microphone is open, and only then: a line that is finishing, typed, failed or a notice is a dot that holds still.
    #[test]
    fn only_a_pill_that_is_listening_breathes() {
        assert!(look(&Caption::Listening(String::new())).breathes, "the microphone is open and nothing is said yet");
        assert!(look(&Caption::Listening("fix the build".into())).breathes, "and it stays open while words come");
        for caption in [
            Caption::Finishing(String::new()),
            Caption::Finishing("fix".into()),
            Caption::Typed("fix".into()),
            Caption::Failed("The microphone is off".into()),
            Caption::Notice("Dictation is on".into()),
        ] {
            assert!(!look(&caption).breathes, "{caption:?}");
        }
    }

    /// A twentieth of a breath at a time, for one breath.
    fn one_breath(level: f32, breathes: bool) -> Vec<f64> {
        (0..20).map(|step| glow(BREATH * step / 20, level, breathes)).collect()
    }

    #[test]
    fn a_microphone_that_hears_nothing_still_shows_that_it_is_open() {
        let silent = one_breath(0.0, true);
        let dimmest = silent.iter().copied().fold(f64::MAX, f64::min);
        let brightest = silent.iter().copied().fold(f64::MIN, f64::max);
        assert!(brightest > dimmest, "the dot swells and fades by itself: {silent:?}");
        assert!(dimmest >= DIM - 1e-9 && brightest <= 1.0 + 1e-9, "inside the range that the voice alone has: {silent:?}");
    }

    #[test]
    fn one_breath_comes_round_into_the_next_and_never_takes_brightness_from_the_voice() {
        let (first, later) = (glow(Duration::from_millis(300), 0.0, true), glow(Duration::from_millis(300) + BREATH, 0.0, true));
        assert!((first - later).abs() < 1e-9, "one breath after another is the same: {first} and {later}");
        for step in 0..40 {
            let now = BREATH * step / 20;
            for level in [0.0_f32, 0.3, 0.7, 1.0] {
                assert!(glow(now, level, true) >= glow(now, level, false) - 1e-12, "{now:?} at {level}");
            }
        }
        assert!((glow(BREATH / 3, 1.0, true) - 1.0).abs() < 1e-9, "a loud voice is as bright as the dot goes, whatever the breath");
    }

    #[test]
    fn a_breath_given_to_the_system_is_the_curve_of_glow_and_comes_round_with_no_corner() {
        let last = BREATH_STEPS as usize;
        for level in [0.0_f32, 0.2, 0.6, 1.0] {
            let frames = breath_frames(level);
            assert_eq!(frames.len(), last + 1, "a step at each end of the breath and the ones between");
            assert!((frames[0] - frames[last]).abs() < 1e-9, "one breath runs into the next: {frames:?}");
            for (step, brightness) in frames.iter().enumerate() {
                let now = BREATH * step as u32 / BREATH_STEPS;
                assert!((brightness - glow(now, level, true)).abs() < 1e-12, "step {step} at {level}: what glow says at that moment");
            }
        }
        assert!(breath_frames(1.0).iter().all(|frame| (frame - 1.0).abs() < 1e-9), "a loud voice holds the dot at full for the whole breath");
        let silent = breath_frames(0.0);
        let (dimmest, brightest) = (silent.iter().copied().fold(f64::MAX, f64::min), silent.iter().copied().fold(f64::MIN, f64::max));
        assert!(dimmest >= DIM - 1e-9 && brightest <= 1.0 + 1e-9 && brightest - dimmest > 0.5, "a silent one lets it swell and fade across the range: {silent:?}");
    }

    #[test]
    fn an_animation_that_is_put_on_starts_where_the_breath_is() {
        assert_eq!(breath_offset(Duration::ZERO), 0.0);
        assert!((breath_offset(BREATH * 3 + Duration::from_millis(500)) - 0.5).abs() < 1e-9, "three breaths and half a second in");
        assert!(breath_offset(BREATH - Duration::from_millis(1)) < BREATH.as_secs_f64(), "never a whole breath: that is the start of the next");
    }

    #[test]
    fn a_dot_that_may_not_move_follows_the_voice_alone() {
        let held = one_breath(0.4, false);
        assert!(held.iter().all(|now| (now - held[0]).abs() < 1e-12), "{held:?}");
        assert!(glow(Duration::ZERO, 0.0, false) < glow(Duration::ZERO, 1.0, false), "the voice still makes it brighter");
    }
}
