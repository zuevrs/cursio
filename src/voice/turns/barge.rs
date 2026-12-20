//! Speaking over the voice: when a person may cut a reply short by talking, and when only a key or a button may.
//!
//! The first guard of a conversation is that the microphone is shut while a reply is said (half duplex). Cutting in by speaking means opening it while the voice is on, which is only
//! sound where the voice cannot come back through it. This module is the one place that says whether that is so, from facts that were read and never from a guess, and the exact reason
//! when it is not. It decides nothing about the order of a conversation (`machine`), measures no sound (`onset`) and reads no device (`route`).
//!
//! Three things are told apart on purpose, because each can be true without the others:
//!
//! - the person's choice (`consent`): what they set counts; where they said nothing it follows what was proven on this system (`offered`), so it is off while nothing was;
//! - what the sound path could do (`Sound::route`): where the voice goes and where the microphone is, as the system says it now;
//! - what is really done to the microphone's sound (`Sound::processing`): read back from the capture that is open, never taken from what was asked of the system.
//!
//! What a way is: `Isolated` is a route on which the voice does not reach the microphone through the room (wired headphones), `Headset` is one device that is both the output and the input (a
//! headset, or a speakerphone, which has the same shape and does not keep the voice out, and which the system does not tell apart from it), and `Cancelled` is a capture from which the system itself
//! takes the voice out and says that it does. Each is tried on its own: what held on wired headphones says nothing of a device that is both, and a pair that was tried admits only its own route,
//! never the other. Nothing else is a way. A comparison of what was heard with what was said (`echo`) is never one: it can drop a phrase that was heard back, it cannot keep the microphone from
//! hearing the voice, and what the person says over a voice that leaks is lost in it.
//!
//! What is proven, and what is not. `PROVEN` lists the pairs of a system and a way that somebody tried on real equipment, with a real person's voice, and that held. It is empty, so no
//! build lets anyone speak over the voice yet: the rest of this feature (the detector, the order, the fixtures) runs against stand-ins, and a stand-in is no device. A pair is added only
//! in a commit that says what was tried (which equipment and system version, which room, how many replies, what the leak was, how often the voice was cut for no one), together with the
//! change of the test that pins the list. The paths that are not built are named in `Limit::NoPath`: the Mac's own voice processing is not turned on at all (the voice that reads a reply is
//! played by the system's speech service and not by the audio engine that holds the capture, so whether the system's canceller has it as its reference is not known), and Windows has no
//! capture that Cursio owns (its recognizers open the microphone themselves, so Cursio has no level to watch and no sound to hand over).
//!
//! Nothing here is a vendor's live mode: it is Cursio's own microphone, recognizer and voice, and a vendor's claim of a live call says nothing about it.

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
        matches!(self, Platform::Mac)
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
}

/// The pairs of a system and a way that were tried on real equipment and held.
pub type Proven = &'static [(Platform, Way)];

/// What was tried on real equipment, and held. None: see the top of this file before adding one.
pub const PROVEN: Proven = &[];

/// Whether a person who has not said either way is taken to want to cut a reply short by speaking: only on a system where something is built to listen and a way was tried on real
/// equipment, so never while nothing is proven. This is no permission: `decide` still asks for hands-free, a microphone that can be watched, a route that keeps the voice out and
/// the way that route allows, in every reply, and the key and the button cut the voice short whatever it says.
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
    /// The microphone heard the voice too loudly to tell a person from it, so it was closed for this call.
    Leaks,
    /// The microphone could not be opened for it, or went quiet, in the system's words where it gave them.
    Mic(String),
    /// The voice was cut short for a sound that turned out to be no person: nothing was said after it. It is closed for what remains of this route.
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
        (sound.processing == Processing::On).then_some(Way::Cancelled),
    ]
    .into_iter()
    .flatten()
    .collect();
    if let Some(way) = open.iter().find(|way| proven.contains(&(platform, **way))) {
        return Ok(*way);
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
    fn nothing_is_proven_in_this_build_so_no_person_can_cut_in_by_speaking() {
        // A way is added to the list only with the note of a check on real equipment (see the top of the file), and this line is mended in the same commit.
        assert_eq!(PROVEN, &[] as Proven);
        // Mended to the new fact: a device that is both the output and the input is a way of its own, and is held back as that.
        for (route, way) in [(Route::Headphones, Way::Isolated), (Route::Headset, Way::Headset)] {
            assert_eq!(decide(Platform::Mac, true, true, &sound(route, Processing::Unknown), PROVEN), Err(Limit::NotProven(way)), "{route:?}");
        }
        assert_eq!(decide(Platform::Mac, true, true, &sound(Route::Speakers, Processing::On), PROVEN), Err(Limit::NotProven(Way::Cancelled)));
        // Nothing is proven, so a person who said nothing is taken to want nothing here, on any system.
        for platform in [Platform::Mac, Platform::Windows, Platform::Other] {
            assert!(!offered(platform, PROVEN), "{platform:?}");
        }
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
        assert!(!offered(Platform::Windows, WINDOWS_PROVEN));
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
        for (platform, proven) in [(Platform::Windows, WINDOWS_PROVEN), (Platform::Other, OTHER_PROVEN)] {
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
