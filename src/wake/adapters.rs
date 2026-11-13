//! The network adapters of a Windows computer, as the candidates that `local_wake_info` chooses the address of this computer from. `getifaddrs` is Unix's, so a PC asks
//! `GetAdaptersInfo` of `iphlpapi`: its answer is plain text and numbers, no program is started, no crate is added and nothing is written. It tells IPv4 only, which is what
//! a magic packet goes over, and it is declared here as `backdrop::win32` declares its calls.

use super::IfCandidate;
use std::net::Ipv4Addr;

/// `IP_ADDR_STRING` of `iptypes.h`: an address and its mask as text that a NUL ends, and the next of a list that is not followed here (the first is the adapter's own).
#[repr(C)]
pub(super) struct IpAddrString {
    _next: *mut IpAddrString,
    address: [u8; 16],
    mask: [u8; 16],
    _context: u32,
}

/// `IP_ADAPTER_INFO` of `iptypes.h`, as far as it is read: the adapter's name, its hardware address and its first IPv4 address. `GetAdaptersInfo` fills a buffer of its own with
/// the whole of each and with the next of them, which `next` leads to, so the fields after the ones that are read are not declared.
#[repr(C)]
pub(super) struct IpAdapterInfo {
    next: *mut IpAdapterInfo,
    _combo_index: u32,
    name: [u8; 260],
    _description: [u8; 132],
    address_length: u32,
    address: [u8; 8],
    _index: u32,
    _kind: u32,
    _dhcp_enabled: u32,
    _current_address: *mut IpAddrString,
    addresses: IpAddrString,
}

/// The most adapters that are read from a list: a list that does not end is not waited for.
pub(super) const MOST: usize = 128;

/// The text that a NUL ends: a field of `iptypes.h` is a fixed row of bytes that holds a string, and is not always full.
fn text_of(bytes: &[u8]) -> &str {
    let end = bytes.iter().position(|&byte| byte == 0).unwrap_or(bytes.len());
    std::str::from_utf8(&bytes[..end]).unwrap_or("")
}

/// What `local_wake_info` asks of one adapter: its hardware address when it is six bytes that are not all zero, and its IPv4 address with the broadcast address of its subnet
/// when the address is one that anything is reached by. Those two come together or not at all, as on the Unix side. An adapter counts as up when it has such an address: one
/// whose cable is out is listed with a zero or a link-local address, not with none.
fn candidate_of(adapter: &IpAdapterInfo) -> IfCandidate {
    let mac = <[u8; 6]>::try_from(&adapter.address[..6]).ok().filter(|mac| adapter.address_length == 6 && *mac != [0u8; 6]);
    let ip = text_of(&adapter.addresses.address)
        .parse::<Ipv4Addr>()
        .ok()
        .filter(|ip| !ip.is_loopback() && !ip.is_unspecified() && !ip.is_link_local());
    let broadcast = ip.and_then(|ip| {
        let mask = u32::from(text_of(&adapter.addresses.mask).parse::<Ipv4Addr>().ok()?);
        let broadcast = Ipv4Addr::from(u32::from(ip) | !mask);
        (mask != 0 && mask != u32::MAX && !broadcast.is_loopback() && !broadcast.is_unspecified()).then_some(broadcast)
    });
    let reached = ip.zip(broadcast);
    IfCandidate {
        name: text_of(&adapter.name).to_string(),
        up: ip.is_some(),
        loopback: false,
        mac,
        ipv4: reached.map(|(ip, _)| ip),
        broadcast: reached.map(|(_, broadcast)| broadcast),
    }
}

/// The candidates of the adapters in the list that starts at `first`, in the order that the system gives them.
///
/// # Safety
/// `first` is null, or the start of a list whose `next` are each null or an adapter that can be read, as `GetAdaptersInfo` leaves them in its buffer.
pub(super) unsafe fn walk(first: *const IpAdapterInfo) -> Vec<IfCandidate> {
    let mut found = Vec::new();
    let mut at = first;
    while !at.is_null() && found.len() < MOST {
        // SAFETY: by the contract of this function, `at` is an adapter that can be read.
        let adapter = unsafe { &*at };
        found.push(candidate_of(adapter));
        at = adapter.next;
    }
    found
}

#[cfg(windows)]
#[link(name = "iphlpapi")]
unsafe extern "system" {
    fn GetAdaptersInfo(adapters: *mut IpAdapterInfo, size: *mut u32) -> u32;
}

/// The adapters of this computer that have an IPv4 address to speak of, as the system lists them. Empty when the system says there are none or does not say.
#[cfg(windows)]
pub(super) fn candidates() -> Vec<IfCandidate> {
    const NO_ERROR: u32 = 0;
    const BUFFER_OVERFLOW: u32 = 111;
    let mut size: u32 = 0;
    // The first call says how big the answer is. It can grow between two calls (an adapter comes up), so a few tries are made.
    for _ in 0..4 {
        // The buffer is made of 8 bytes at a time, so that what the system writes in it lies where a pointer may.
        let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
        let start = if size == 0 { std::ptr::null_mut() } else { buffer.as_mut_ptr().cast::<IpAdapterInfo>() };
        // SAFETY: `start` is null with a size of 0, or the start of a buffer of at least `size` bytes, which the call fills and does not keep; `size` is a number that it reads and sets.
        match unsafe { GetAdaptersInfo(start, &mut size) } {
            NO_ERROR => {
                // SAFETY: the call has filled `buffer` with a list that ends in a null, and `buffer` lives to the end of the walk.
                return unsafe { walk(buffer.as_ptr().cast()) };
            }
            BUFFER_OVERFLOW => continue,
            _ => return Vec::new(),
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests;
