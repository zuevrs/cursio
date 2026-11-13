//! The adapters of a Windows computer as candidates for the address that wakes it (`wake::adapters`): what an adapter's text and numbers say, the list that is walked, and the
//! layout of the part of it that is read, which the tests of any system can read, as the calls themselves are only asked on Windows.

use super::*;

const MAC: [u8; 6] = [0x00, 0x1b, 0x44, 0x11, 0x3a, 0xb7];
const GUID: &str = "{4F5A0C2E-1B7D-4C8E-9A31-6D2E8B0F7A15}";

/// An adapter as `GetAdaptersInfo` leaves it: its name, its hardware address, and the text of its first address and mask.
fn adapter(name: &str, mac: &[u8], ip: &str, mask: &str) -> IpAdapterInfo {
    fn padded<const N: usize>(bytes: &[u8]) -> [u8; N] {
        let mut out = [0u8; N];
        out[..bytes.len()].copy_from_slice(bytes);
        out
    }
    IpAdapterInfo {
        next: std::ptr::null_mut(),
        _combo_index: 0,
        name: padded(name.as_bytes()),
        _description: [0; 132],
        address_length: mac.len() as u32,
        address: padded(mac),
        _index: 0,
        _kind: 6,
        _dhcp_enabled: 1,
        _current_address: std::ptr::null_mut(),
        addresses: IpAddrString { _next: std::ptr::null_mut(), address: padded(ip.as_bytes()), mask: padded(mask.as_bytes()), _context: 0 },
    }
}

#[test]
fn an_adapter_with_an_address_and_a_mask_gives_its_hardware_address_and_the_broadcast_of_its_subnet() {
    for (ip, mask, broadcast) in [
        ("192.168.1.20", "255.255.255.0", "192.168.1.255"),
        ("10.1.2.3", "255.255.0.0", "10.1.255.255"),
        ("172.16.5.9", "255.255.255.252", "172.16.5.11"),
        ("100.64.3.7", "255.192.0.0", "100.127.255.255"),
    ] {
        let found = candidate_of(&adapter(GUID, &MAC, ip, mask));
        assert_eq!(found.name, GUID);
        assert!(found.up && !found.loopback, "{ip}");
        assert_eq!(found.mac, Some(MAC), "{ip}");
        assert_eq!(found.ipv4, Some(ip.parse::<Ipv4Addr>().unwrap()), "{ip}");
        assert_eq!(found.broadcast, Some(broadcast.parse::<Ipv4Addr>().unwrap()), "{ip} with {mask}");
    }
}

#[test]
fn an_adapter_that_is_not_connected_has_no_address_to_wake_it_by_and_is_not_up() {
    for (ip, mask) in [("0.0.0.0", "0.0.0.0"), ("169.254.3.4", "255.255.0.0"), ("127.0.0.1", "255.0.0.0"), ("", ""), ("not an address", "255.255.255.0")] {
        let found = candidate_of(&adapter("x", &MAC, ip, mask));
        assert!(!found.up, "{ip:?} is no address that anything is reached by");
        assert_eq!((found.ipv4, found.broadcast), (None, None), "{ip:?}");
    }
    // A mask that leaves no host part or no net part gives no broadcast address, and the Unix side leaves such an address out in the same way.
    for mask in ["255.255.255.255", "0.0.0.0", "garbage", ""] {
        let found = candidate_of(&adapter("x", &MAC, "192.168.1.20", mask));
        assert_eq!((found.ipv4, found.broadcast), (None, None), "{mask:?}");
    }
    // The broadcast address of a subnet that ends in the loopback range is not one to send a packet to either.
    let found = candidate_of(&adapter("x", &MAC, "126.0.0.1", "128.0.0.0"));
    assert_eq!((found.ipv4, found.broadcast), (None, None));
}

#[test]
fn a_hardware_address_is_six_bytes_and_not_all_zero() {
    for (mac, is_one) in [(&MAC[..], true), (&[0u8; 6][..], false), (&[][..], false), (&[1, 2, 3, 4, 5][..], false), (&[1, 2, 3, 4, 5, 6, 7, 8][..], false)] {
        let found = candidate_of(&adapter("x", mac, "192.168.1.20", "255.255.255.0"));
        assert_eq!(found.mac.is_some(), is_one, "{mac:?}");
    }
}

#[test]
fn a_name_or_an_address_that_fills_its_whole_field_or_holds_bytes_that_are_no_text_is_read_without_a_fault() {
    let full = "a".repeat(260);
    let found = candidate_of(&adapter(&full, &MAC, "192.168.1.20", "255.255.255.0"));
    assert_eq!(found.name.len(), 260);
    let mut odd = adapter("x", &MAC, "192.168.1.20", "255.255.255.0");
    odd.name[0] = 0xff;
    odd.addresses.address[0] = 0xff;
    let found = candidate_of(&odd);
    assert_eq!((found.name.as_str(), found.up), ("", false), "bytes that are no text are no name and no address");
}

#[test]
fn the_list_is_walked_in_its_order_to_its_end_and_a_list_that_loops_is_not_walked_for_ever() {
    let mut nodes: Vec<IpAdapterInfo> =
        ["a", "b", "c"].iter().enumerate().map(|(place, name)| adapter(name, &MAC, &format!("10.0.0.{}", place + 1), "255.255.255.0")).collect();
    let base = nodes.as_mut_ptr();
    // SAFETY: `base` is the start of three nodes in a row, so each of the offsets is one of them.
    unsafe {
        (*base).next = base.add(1);
        (*base.add(1)).next = base.add(2);
    }
    // SAFETY: the list is these three nodes, which live to the end of the test, and it ends in a null.
    let names: Vec<String> = unsafe { walk(base) }.into_iter().map(|found| found.name).collect();
    assert_eq!(names, ["a", "b", "c"]);
    // SAFETY: null is the empty list.
    assert!(unsafe { walk(std::ptr::null()) }.is_empty());
    // SAFETY: the third now leads back to the first, which is still one of the three.
    unsafe { (*base.add(2)).next = base };
    // SAFETY: the list is a ring of the three nodes, and the walk stops after `MOST`.
    assert_eq!(unsafe { walk(base) }.len(), MOST);
}

/// The numbers are those of `iptypes.h` worked out by hand for a 64-bit system (`MAX_ADAPTER_NAME_LENGTH` is 256, the description's 128, the hardware address's 8, an address
/// as text 16, each with 4 more for the NUL where the header adds them), so the part that is declared lies where the system writes it.
#[cfg(target_pointer_width = "64")]
#[test]
fn the_declared_part_of_the_adapter_lies_where_the_header_puts_it() {
    use std::mem::{offset_of, size_of};
    assert_eq!(offset_of!(IpAdapterInfo, name), 12);
    assert_eq!(offset_of!(IpAdapterInfo, address_length), 404);
    assert_eq!(offset_of!(IpAdapterInfo, address), 408);
    assert_eq!(offset_of!(IpAdapterInfo, addresses), 440);
    assert_eq!(size_of::<IpAddrString>(), 48);
    assert_eq!(offset_of!(IpAddrString, address), 8);
    assert_eq!(offset_of!(IpAddrString, mask), 24);
}

/// This computer's own adapters, asked of the system: what is read is read as a name and an address and a hardware address are, whatever computer it is.
#[cfg(windows)]
#[test]
fn the_adapters_of_this_computer_are_read_with_their_names_and_hardware_addresses() {
    let found = candidates();
    if found.is_empty() {
        // A computer with no adapter that has an IPv4 address has nothing to read.
        return;
    }
    for one in &found {
        assert!(one.name.starts_with('{') && one.name.ends_with('}'), "an adapter is named by a GUID: {:?}", one.name);
        assert!(one.mac.is_none_or(|mac| mac != [0; 6]), "{:?}", one.name);
        assert_eq!(one.ipv4.is_some(), one.broadcast.is_some(), "{:?}: an address comes with its broadcast or not at all", one.name);
    }
    assert!(found.iter().any(|one| one.mac.is_some()), "some adapter of the list has a hardware address of six bytes");
}

/// The lookup that Wake is offered by uses these adapters: when one of them has a hardware address and a broadcast address there is an answer, and it is the address of one of them.
#[cfg(windows)]
#[test]
fn the_address_that_wakes_this_computer_is_found_among_its_adapters() {
    if std::env::var_os("CURSIO_FAKE_WAKE").is_some() {
        // A faked answer is not one of the adapters'.
        return;
    }
    let valid: Vec<IfCandidate> = candidates().into_iter().filter(|one| one.up && !one.loopback && one.mac.is_some() && one.broadcast.is_some()).collect();
    if valid.is_empty() {
        return;
    }
    let found = crate::wake::local_wake_info().expect("an adapter has a hardware address and a broadcast address, so there is an address to wake this computer by");
    assert!(
        valid.iter().any(|one| {
            let info = crate::wake::to_wake_info(one);
            (info.mac, info.broadcast) == (found.mac.clone(), found.broadcast.clone())
        }),
        "the answer is the address of one of the adapters that have both"
    );
}
