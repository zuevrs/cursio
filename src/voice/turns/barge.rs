//! Route policy for speaking over playback. Eligibility still needs a live watch.
//! Headphones isolate playback, headsets use the level guard and other inputs need echo cancellation.

/// The systems that a conversation runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Mac,
    Windows,
    /// Anything else: a build that has no spoken conversation of its own.
    Other,
}

impl Platform {
    /// The system that this build is for.
    pub const fn here() -> Platform {
        if cfg!(target_os = "macos") {
            Platform::Mac
        } else if cfg!(windows) {
            Platform::Windows
        } else {
            Platform::Other
        }
    }

    /// Whether anything is built here to listen while the voice is on. Where it is not, a key or a button is the only way to cut the voice short, and the limit says so.
    pub const fn has_a_path(self) -> bool {
        matches!(self, Platform::Mac | Platform::Windows)
    }
}

/// Where the voice goes and where the microphone is, as the system says it now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Route {
    /// The system did not say, or could not be asked. That is no claim either way.
    #[default]
    Unknown,
    /// The voice comes out of loudspeakers: the room hears it, and the microphone hears the room.
    Speakers,
    /// Wired headphones: the loudspeakers are silent and the sound goes to the ears.
    Headphones,
    /// One device that is both where the voice goes and where the microphone is, over Bluetooth or a cable. A speakerphone has the same shape and does not keep the voice out, and the system does
    /// not say which it is, so this is no isolated route: it is a way of its own (`Way::Headset`) that has to be tried on its own, and the detector (`onset`) still closes the microphone when it
    /// hears the voice, so that the way is only as good as that.
    Headset,
    /// Something else that the system names: a display, a network speaker, a virtual or an aggregate device. Nothing is known of how it sounds in the room.
    Other,
}

impl Route {
    /// The voice does not reach the microphone through the room on this route: wired headphones, where the loudspeakers are silent. A device that is both the output and the input is not told from a
    /// speakerphone, so it is not here.
    pub fn isolated(self) -> bool {
        matches!(self, Route::Headphones)
    }
}

/// What the system does to the sound of the capture that is open, as the capture says it (a read of the open capture, not of a request).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Processing {
    /// Nothing is open to read, or the system did not say.
    #[default]
    Unknown,
    /// The capture is as the microphone gives it.
    Off,
    /// The system takes out of the capture what is played, and says that it does.
    On,
}

#[cfg(any(windows, test))]
impl Processing {
    /// An enabled effect on an unbound or changed render route is inconclusive.
    pub(crate) fn windows_aec(effect: Option<bool>, bound: bool) -> Self {
        match (effect, bound) {
            (Some(true), true) => Self::On,
            (Some(false), _) => Self::Off,
            _ => Self::Unknown,
        }
    }

    pub(crate) fn permits_watch(self, route: Route) -> bool {
        matches!(route, Route::Headphones | Route::Headset) || (route == Route::Speakers && self == Self::On)
    }
}

/// The sound path at one moment, with whether the microphone can be watched at all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sound {
    pub route: Route,
    pub processing: Processing,
    /// The microphone can be opened for its level alone, with nothing handed to the recognizer (`Microphone::watch`).
    pub watch: bool,
}

/// How the voice is kept out of what the microphone hears while a person cuts in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// The route keeps it out (`Route::isolated`): wired headphones.
    Isolated,
    /// The system takes it out of the capture and says so (`Processing::On`).
    Cancelled,
    /// One device is both where the voice goes and where the microphone is (`Route::Headset`): a headset keeps the voice out and a speakerphone does not, and the system does not say which, so what
    /// was tried on wired headphones is no proof of it.
    Headset,
    /// Windows may measure the stream during startup. Only active cancellation
    /// on the verified speaker route can authorize an interruption.
    ActiveCancellationOnly,
}

/// Enabled paths, narrowed by tests or by the host. This list is not hardware evidence.
pub type Proven = &'static [(Platform, Way)];

#[cfg(test)]
pub(super) const BUILT_IN_CALL: Proven = &[(Platform::Mac, Way::Cancelled)];

pub const PROVEN: Proven = &[
    (Platform::Mac, Way::Isolated), (Platform::Mac, Way::Headset), (Platform::Mac, Way::Cancelled),
    (Platform::Windows, Way::Isolated), (Platform::Windows, Way::Headset), (Platform::Windows, Way::ActiveCancellationOnly),
];

pub fn offered(platform: Platform, proven: Proven) -> bool {
    platform.has_a_path() && proven.iter().any(|(system, _)| *system == platform)
}

/// Why a person cannot cut in by speaking just now. Each says exactly what is missing, so that the window can say it and the key or the button is left as the way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Limit {
    /// The person did not ask for it. Nothing is said of it anywhere.
    NotAsked,
    /// Nothing is built on this system to listen while the voice is on.
    NoPath(Platform),
    /// Only hands-free has a microphone that opens by itself, and the person talks by holding a key.
    NotHandsFree,
    /// The microphone cannot be opened for its level alone, so it would have to hear words (and the voice) to hear a person.
    NoWatch,
    /// The voice comes out of loudspeakers.
    Speakers,
    /// The system did not say where the voice goes.
    UnknownRoute,
    /// The voice goes to something that is not told apart from loudspeakers.
    OtherRoute,
    /// A way is open here and was never tried on real equipment, so it stays off.
    NotProven(Way),
    /// The microphone heard the voice too loudly to tell a person from it, so it was closed for this reply.
    Leaks,
    /// The microphone could not be opened for it, or went quiet, in the system's words where it gave them.
    Mic(String),
    /// The voice was cut short for a sound that turned out to be no person: nothing was said after it. It is closed until the next reply.
    Mistook,
}

/// What a conversation says of cutting in, for the strip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CutIn {
    /// Not asked for, which is the usual: nothing is said of it.
    Off,
    /// Allowed on this sound path: the microphone is open for a person, and for nothing else, while a reply is said.
    On(Way),
    /// Asked for and held back, and why.
    Held(Limit),
}

impl CutIn {
    /// What a decision comes to, for the strip.
    pub fn of(decision: &Result<Way, Limit>) -> CutIn {
        match decision {
            Ok(way) => CutIn::On(*way),
            Err(Limit::NotAsked) => CutIn::Off,
            Err(limit) => CutIn::Held(limit.clone()),
        }
    }
}

/// Whether a person who asked for it may cut in by speaking, on this system, with this sound path, in this mode, under what was proven. The first thing that is missing is the answer:
/// what the person chose comes first, then whether anything is built, then the mode and the microphone, then the route, and last whether the way that the route allows was ever tried.
pub fn decide(platform: Platform, asked: bool, hands_free: bool, sound: &Sound, proven: Proven) -> Result<Way, Limit> {
    if !asked {
        return Err(Limit::NotAsked);
    }
    if !platform.has_a_path() {
        return Err(Limit::NoPath(platform));
    }
    if !hands_free {
        return Err(Limit::NotHandsFree);
    }
    if !sound.watch {
        return Err(Limit::NoWatch);
    }
    let open: Vec<Way> = [
        sound.route.isolated().then_some(Way::Isolated),
        (sound.route == Route::Headset).then_some(Way::Headset),
        (sound.processing == Processing::On && (platform != Platform::Windows || sound.route == Route::Speakers))
            .then_some(Way::Cancelled),
    ]
    .into_iter()
    .flatten()
    .collect();
    for &way in &open {
        if proven.contains(&(platform, way))
            || (way == Way::Cancelled && proven.contains(&(platform, Way::ActiveCancellationOnly)))
        {
            return Ok(way);
        }
    }
    match open.first() {
        Some(way) => Err(Limit::NotProven(*way)),
        None => Err(match sound.route {
            Route::Speakers => Limit::Speakers,
            Route::Other => Limit::OtherRoute,
            Route::Unknown | Route::Headphones | Route::Headset => Limit::UnknownRoute,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAC_PROVEN: Proven = &[(Platform::Mac, Way::Isolated)];
    const BOTH_PROVEN: Proven = &[(Platform::Mac, Way::Isolated), (Platform::Mac, Way::Cancelled)];
    const MAC_HEADSET_PROVEN: Proven = &[(Platform::Mac, Way::Headset)];
    const BOTH_ISOLATING_PROVEN: Proven = &[(Platform::Mac, Way::Isolated), (Platform::Mac, Way::Headset)];
    const WINDOWS_PROVEN: Proven = &[(Platform::Windows, Way::Isolated), (Platform::Windows, Way::Cancelled)];
    const OTHER_PROVEN: Proven = &[(Platform::Other, Way::Isolated), (Platform::Other, Way::Cancelled)];

    fn sound(route: Route, processing: Processing) -> Sound {
        Sound { route, processing, watch: true }
    }

    #[test]
    fn desktop_calls_accept_isolation_headsets_and_live_echo_cancellation() {
        // Device processing can also belong to an external microphone.
        for platform in [Platform::Mac, Platform::Windows] {
            assert!(offered(platform, PROVEN));
            for (route, way) in [(Route::Headphones, Way::Isolated), (Route::Headset, Way::Headset)] {
                assert_eq!(decide(platform, true, true, &sound(route, Processing::Off), PROVEN), Ok(way));
            }
            assert_eq!(decide(platform, true, true, &sound(Route::Speakers, Processing::On), PROVEN), Ok(Way::Cancelled));
            // Windows readback only establishes a known render route.
            for route in [Route::Unknown, Route::Other] {
                assert_eq!(decide(platform, true, true, &sound(route, Processing::On), PROVEN).is_ok(), platform == Platform::Mac);
            }
        }
        assert!(!offered(Platform::Other, PROVEN));
    }

    #[test]
    fn onset_only_reaches_a_verified_watch() {
        use super::super::onset::{FRAME, Onset, Sight, Tuning};
        for platform in [Platform::Mac, Platform::Windows] {
            for (route, processing, eligible) in [
                (Route::Speakers, Processing::Unknown, false), (Route::Speakers, Processing::Off, false),
                (Route::Speakers, Processing::On, true), (Route::Headset, Processing::Off, true),
            ] {
                let now = std::time::Instant::now();
                let mut onset = Onset::new(Tuning::default(), now);
                if route == Route::Speakers { onset.require_words(); }
                let levels = [0.01, 0.01, 0.01, 0.01, 0.01, 0.24, 0.51, 0.48];
                let cut = decide(platform, true, true, &sound(route, processing), PROVEN).is_ok()
                    && matches!(onset.batch(&levels, now + FRAME * 8), Sight::Person { .. });
                assert_eq!(cut, eligible);
            }
        }
    }

    #[test]
    fn windows_requires_both_the_effect_and_its_render_reference() {
        for (effect, bound, expected) in [
            (None, false, Processing::Unknown), (None, true, Processing::Unknown),
            (Some(false), true, Processing::Off), (Some(true), false, Processing::Unknown),
            (Some(true), true, Processing::On),
        ] {
            let state = Processing::windows_aec(effect, bound);
            assert_eq!(state, expected);
            for route in [Route::Speakers, Route::Unknown, Route::Other, Route::Headphones, Route::Headset] {
                assert_eq!(state.permits_watch(route), decide(Platform::Windows, true, true, &sound(route, state), PROVEN).is_ok());
            }
        }
    }

    #[test]
    fn windows_speakers_require_a_live_watch_and_positive_echo_cancellation_readback() {
        // An unknown route must not authorize opening an unprocessed speaker watch to probe for AEC.
        assert!(!PROVEN.contains(&(Platform::Windows, Way::Cancelled)));
        let decide_now = |input: &Sound| decide(Platform::Windows, true, true, input, PROVEN);
        let mut input = sound(Route::Speakers, Processing::On);
        assert_eq!(decide_now(&input), Ok(Way::Cancelled));
        for processing in [Processing::Off, Processing::Unknown] {
            input.processing = processing;
            assert_eq!(decide_now(&input), Err(Limit::Speakers));
        }
        input.processing = Processing::On;
        input.watch = false;
        assert_eq!(decide_now(&input), Err(Limit::NoWatch));
    }

    #[test]
    fn a_person_who_said_nothing_is_taken_to_want_it_only_where_a_way_was_tried_and_something_is_built() {
        assert!(!offered(Platform::Mac, &[]));
        assert!(offered(Platform::Mac, MAC_PROVEN));
        assert!(offered(Platform::Mac, BOTH_PROVEN));
        // A way tried on one system says nothing of another, and where nothing is built a way that is listed is no way.
        assert!(!offered(Platform::Mac, WINDOWS_PROVEN));
        assert!(!offered(Platform::Mac, OTHER_PROVEN));
        assert!(!offered(Platform::Windows, MAC_PROVEN));
        assert!(!offered(Platform::Other, MAC_PROVEN));
        assert!(offered(Platform::Windows, WINDOWS_PROVEN));
        assert!(!offered(Platform::Other, OTHER_PROVEN));
    }

    #[test]
    fn a_person_who_did_not_ask_is_told_nothing_whatever_the_sound_is() {
        for platform in [Platform::Mac, Platform::Windows, Platform::Other] {
            assert_eq!(decide(platform, false, true, &sound(Route::Headphones, Processing::On), BOTH_PROVEN), Err(Limit::NotAsked));
        }
        assert_eq!(CutIn::of(&Err(Limit::NotAsked)), CutIn::Off);
    }

    #[test]
    fn a_proven_isolated_route_allows_it_and_a_route_that_is_not_isolated_never_does() {
        // Mended to the new fact: a device that is both the output and the input is no isolated route any more, so it leaves this list and has a test of its own below.
        assert_eq!(decide(Platform::Mac, true, true, &sound(Route::Headphones, Processing::Off), MAC_PROVEN), Ok(Way::Isolated));
        assert_eq!(decide(Platform::Mac, true, true, &sound(Route::Speakers, Processing::Off), MAC_PROVEN), Err(Limit::Speakers));
        assert_eq!(decide(Platform::Mac, true, true, &sound(Route::Other, Processing::Off), MAC_PROVEN), Err(Limit::OtherRoute));
        assert_eq!(decide(Platform::Mac, true, true, &sound(Route::Unknown, Processing::Off), MAC_PROVEN), Err(Limit::UnknownRoute));
    }

    #[test]
    fn the_systems_own_cancelling_counts_only_where_the_capture_says_it_is_on() {
        for processing in [Processing::Off, Processing::Unknown] {
            assert_eq!(decide(Platform::Mac, true, true, &sound(Route::Speakers, processing), BOTH_PROVEN), Err(Limit::Speakers), "{processing:?}");
        }
        assert_eq!(decide(Platform::Mac, true, true, &sound(Route::Speakers, Processing::On), BOTH_PROVEN), Ok(Way::Cancelled));
        // A way that was proven does not make another one proven.
        assert_eq!(decide(Platform::Mac, true, true, &sound(Route::Speakers, Processing::On), MAC_PROVEN), Err(Limit::NotProven(Way::Cancelled)));
    }

    #[test]
    fn a_route_that_keeps_the_voice_out_is_preferred_to_a_cancelling_that_is_not_proven() {
        assert_eq!(decide(Platform::Mac, true, true, &sound(Route::Headphones, Processing::On), MAC_PROVEN), Ok(Way::Isolated));
        assert_eq!(decide(Platform::Mac, true, true, &sound(Route::Headphones, Processing::On), BOTH_PROVEN), Ok(Way::Isolated));
    }

    #[test]
    fn a_way_that_was_tried_admits_its_own_route_and_never_another() {
        // What held on wired headphones says nothing of a device that is both the output and the input, which may be a speakerphone that does not keep the voice out of the microphone.
        assert_eq!(decide(Platform::Mac, true, true, &sound(Route::Headset, Processing::Off), MAC_PROVEN), Err(Limit::NotProven(Way::Headset)));
        assert_eq!(decide(Platform::Mac, true, true, &sound(Route::Headphones, Processing::Off), MAC_HEADSET_PROVEN), Err(Limit::NotProven(Way::Isolated)));
        assert_eq!(decide(Platform::Mac, true, true, &sound(Route::Headset, Processing::Off), MAC_HEADSET_PROVEN), Ok(Way::Headset));
        // A route that keeps the voice out of nothing is let in by no pair.
        for route in [Route::Speakers, Route::Other, Route::Unknown] {
            assert!(decide(Platform::Mac, true, true, &sound(route, Processing::Off), BOTH_ISOLATING_PROVEN).is_err(), "{route:?}");
        }
        assert_eq!(decide(Platform::Mac, true, true, &sound(Route::Headset, Processing::Off), BOTH_ISOLATING_PROVEN), Ok(Way::Headset));
        // Where the capture also says that the system cancels the voice, the way that was tried is the one that is taken, and the other is no proof of it.
        assert_eq!(decide(Platform::Mac, true, true, &sound(Route::Headset, Processing::On), MAC_HEADSET_PROVEN), Ok(Way::Headset));
        assert_eq!(decide(Platform::Mac, true, true, &sound(Route::Headset, Processing::On), MAC_PROVEN), Err(Limit::NotProven(Way::Headset)));
    }

    #[test]
    fn only_wired_headphones_keep_the_voice_out_of_the_room_by_their_route() {
        assert!(Route::Headphones.isolated());
        for route in [Route::Headset, Route::Speakers, Route::Other, Route::Unknown] {
            assert!(!route.isolated(), "{route:?}");
        }
    }

    #[test]
    fn a_system_with_nothing_built_says_so_whatever_was_proven_and_whatever_the_sound_is() {
        for (platform, proven) in [(Platform::Other, OTHER_PROVEN)] {
            assert_eq!(decide(platform, true, true, &sound(Route::Headphones, Processing::On), proven), Err(Limit::NoPath(platform)));
        }
    }

    #[test]
    fn only_hands_free_has_a_microphone_that_opens_by_itself() {
        assert_eq!(decide(Platform::Mac, true, false, &sound(Route::Headphones, Processing::On), BOTH_PROVEN), Err(Limit::NotHandsFree));
    }

    #[test]
    fn a_microphone_that_cannot_be_watched_for_its_level_alone_is_no_way_to_hear_a_person() {
        let blind = Sound { route: Route::Headphones, processing: Processing::On, watch: false };
        assert_eq!(decide(Platform::Mac, true, true, &blind, BOTH_PROVEN), Err(Limit::NoWatch));
    }

    #[test]
    fn what_is_said_of_it_follows_the_decision() {
        assert_eq!(CutIn::of(&Ok(Way::Isolated)), CutIn::On(Way::Isolated));
        assert_eq!(CutIn::of(&Err(Limit::Speakers)), CutIn::Held(Limit::Speakers));
        assert_eq!(CutIn::of(&Err(Limit::Mic("gone".into()))), CutIn::Held(Limit::Mic("gone".into())));
    }
}
