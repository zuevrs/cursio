//! Where the voice goes, as the system says it now.
//!
//! A sound path is named from facts that the system gives about the two devices that the Mac would use, never from a guess at what their names suggest. The reading opens no device and
//! reads no sound: it asks the system which output and which input are the default ones, how each is joined to the Mac, and, for the built-in output, what it is going out of. That is why
//! it can be asked as often as every beat of a conversation, and why the system's own sign of an open microphone has nothing to show for it.
//!
//! What it can tell and what it cannot. Wired headphones on the built-in output are told by the system (the data source of the output is the headphone jack). A Bluetooth or USB
//! device that is both the output and the input is a headset or a speakerphone, and the system does not say which, so both are `Route::Headset`: no isolated route, but a way of its own
//! that has to be tried on its own (`barge`), and the detector (`onset`) closes the microphone when it hears the voice come back. A Bluetooth or USB output that is not also the input, a
//! screen, a network speaker and a virtual device are `Route::Other`: nothing is known of how they sound in the room. The built-in loudspeakers are `Route::Speakers`. When the system does
//! not answer, the route is `Route::Unknown`, which is no claim either way.

use super::barge::Route;
use super::ports::Routes;

mod input;
pub(super) use input::Selection;

#[cfg(target_os = "macos")]
use mac::input_id;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows::input_id;

/// How a device is joined to the Mac.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    BuiltIn,
    Usb,
    Bluetooth,
    /// A display, over HDMI, DisplayPort or Thunderbolt.
    Screen,
    /// AirPlay and the like: the sound goes through a network to something that is not this Mac.
    Network,
    /// A device that is made of others, or that is software.
    Virtual,
    Other,
}

/// What a device says its sound goes out of, which the system gives for the built-in output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Headphones,
    Speakers,
    /// Another connector (a line out): the system does not say what is on the other end of it.
    Other,
    /// The device names no source.
    Unsaid,
}

/// What the system says of one device, in one direction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Port {
    /// The same device is the same number while it is joined.
    pub device: u32,
    /// The system's stable name of the device with the direction cut off, which a headset's two directions share. Empty when the system gave none.
    pub base: String,
    pub transport: Transport,
    pub source: Source,
}

impl Port {
    /// The output and the input are the two sides of one device.
    fn same_device(&self, other: &Port) -> bool {
        self.device == other.device || (!self.base.is_empty() && self.base == other.base)
    }
}

/// What the sound path is, from what the system says of the default output and the default input.
pub fn classify(output: Option<&Port>, input: Option<&Port>) -> Route {
    let Some(output) = output else {
        return Route::Unknown;
    };
    match output.transport {
        Transport::BuiltIn => match output.source {
            Source::Headphones => Route::Headphones,
            Source::Speakers if input.is_some_and(|p| p.transport == Transport::BuiltIn) => Route::Speakers,
            Source::Speakers => Route::Other,
            Source::Other => Route::Other,
            Source::Unsaid => Route::Unknown,
        },
        Transport::Usb | Transport::Bluetooth => match input {
            Some(input) if output.same_device(input) => Route::Headset,
            _ => Route::Other,
        },
        Transport::Screen | Transport::Network | Transport::Virtual | Transport::Other => Route::Other,
    }
}

/// The system's own reading of the route; where the system cannot be asked, it is not known.
pub struct SystemRoutes;

impl Routes for SystemRoutes {
    fn route(&mut self) -> Route {
        #[cfg(target_os = "macos")]
        {
            mac::read()
        }
        #[cfg(windows)]
        {
            windows::output_route()
        }
        #[cfg(not(any(target_os = "macos", windows)))]
        {
            Route::Unknown
        }
    }
}

/// A route that is never known: for a build that has nothing to read it with, and for a conversation that was given no reader.
pub struct NoRoutes;

impl Routes for NoRoutes {
    fn route(&mut self) -> Route {
        Route::Unknown
    }
}

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub(super) use mac::playback_device;

#[cfg(test)]
mod tests {
    use super::*;

    fn port(device: u32, base: &str, transport: Transport, source: Source) -> Port {
        Port { device, base: base.into(), transport, source }
    }

    fn built_in(device: u32, source: Source) -> Port {
        port(device, "BuiltIn", Transport::BuiltIn, source)
    }

    #[test]
    fn the_built_in_output_is_told_by_what_it_goes_out_of() {
        let mic = built_in(2, Source::Unsaid);
        let speaker = built_in(1, Source::Speakers);
        assert_eq!(classify(Some(&speaker), None), Route::Other);
        assert_eq!(classify(Some(&speaker), Some(&port(3, "usb", Transport::Usb, Source::Unsaid))), Route::Other);
        assert_eq!(classify(Some(&built_in(1, Source::Headphones)), Some(&mic)), Route::Headphones);
        assert_eq!(classify(Some(&built_in(1, Source::Speakers)), Some(&mic)), Route::Speakers);
        assert_eq!(classify(Some(&built_in(1, Source::Other)), Some(&mic)), Route::Other);
        assert_eq!(classify(Some(&built_in(1, Source::Unsaid)), Some(&mic)), Route::Unknown);
    }

    #[test]
    fn a_device_that_is_both_the_output_and_the_input_is_a_headset() {
        for transport in [Transport::Bluetooth, Transport::Usb] {
            let out = port(7, "AA-BB:output", transport, Source::Unsaid);
            let same_number = port(7, "AA-BB:input", transport, Source::Unsaid);
            let same_name = port(8, "AA-BB", transport, Source::Unsaid);
            assert_eq!(classify(Some(&out), Some(&same_number)), Route::Headset, "{transport:?}");
            assert_eq!(classify(Some(&port(7, "AA-BB", transport, Source::Unsaid)), Some(&same_name)), Route::Headset, "{transport:?}");
        }
    }

    #[test]
    fn a_bluetooth_or_usb_output_with_another_microphone_says_nothing_of_the_room() {
        for transport in [Transport::Bluetooth, Transport::Usb] {
            let out = port(7, "SPEAKER", transport, Source::Unsaid);
            assert_eq!(classify(Some(&out), Some(&built_in(2, Source::Unsaid))), Route::Other, "{transport:?}");
            assert_eq!(classify(Some(&out), None), Route::Other, "{transport:?}");
        }
    }

    #[test]
    fn a_name_that_the_system_did_not_give_is_never_taken_for_the_same_device() {
        let out = port(7, "", Transport::Usb, Source::Unsaid);
        let input = port(8, "", Transport::Usb, Source::Unsaid);
        assert_eq!(classify(Some(&out), Some(&input)), Route::Other);
    }

    #[test]
    fn a_screen_a_network_speaker_and_a_virtual_device_are_not_told_apart_from_loudspeakers() {
        for transport in [Transport::Screen, Transport::Network, Transport::Virtual, Transport::Other] {
            let out = port(9, "X", transport, Source::Headphones);
            assert_eq!(classify(Some(&out), Some(&port(9, "X", transport, Source::Unsaid))), Route::Other, "{transport:?}");
        }
    }

    #[test]
    fn no_output_at_all_is_a_route_that_is_not_known() {
        assert_eq!(classify(None, Some(&built_in(2, Source::Unsaid))), Route::Unknown);
        assert_eq!(classify(None, None), Route::Unknown);
        assert_eq!(NoRoutes.route(), Route::Unknown);
    }
}
