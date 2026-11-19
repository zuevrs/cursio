//! Wake-on-LAN magic packet construction, local network interface lookup via `getifaddrs` (`GetAdaptersInfo` on Windows),
//! UDP broadcast sender, and the `cursio wake NAME [--json]` command.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
#[cfg(unix)]
use std::ffi::CStr;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::{Mutex, OnceLock};

/// The adapters of a Windows computer, read as candidates for the address that wakes it; its parsing is also built for the tests of every system.
#[cfg(any(windows, test))]
mod adapters;

/// Honest one-line explanation shown after pressing "Wake" or running `cursio wake NAME`.
pub const WAKE_SENT_MESSAGE: &str =
    "Sent. A computer takes up to a minute to wake; Cursio keeps trying to connect.";

/// Honest one-line tooltip on the "Wake" button explaining when Wake-on-LAN works.
#[cfg(feature = "gui")]
pub const WAKE_TOOLTIP: &str =
    "Wake-on-LAN sends a broadcast packet on the local network. It works when the sleeping computer is on Ethernet on the same LAN (or a router forwards it), and has Wake for network access enabled.";

/// The hardware and IPv4 broadcast address of a server's main network interface, sent in `Reply::Welcome`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WakeInfo {
    pub mac: String,
    pub broadcast: String,
}

fn sent_episodes() -> &'static Mutex<HashSet<String>> {
    static SENT: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    SENT.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Records that "Wake" was pressed for `machine` in the current failure episode.
pub fn mark_sent(machine: &str) {
    let name = machine.trim();
    if !name.is_empty() {
        sent_episodes()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(name.to_string());
    }
}

/// Clears the "Wake" sent state for `machine` when a connection succeeds.
pub fn clear_sent(machine: &str) {
    let name = machine.trim();
    if !name.is_empty() {
        sent_episodes()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(name);
    }
}

/// Whether "Wake" has been pressed for `machine` during its current failure episode.
#[cfg(feature = "gui")]
pub fn wake_sent(machine: &str) -> bool {
    let name = machine.trim();
    !name.is_empty()
        && sent_episodes()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(name)
}

/// Builds the 102-byte Wake-on-LAN magic packet: 6 bytes of `0xFF` followed by the 6-byte MAC address 16 times.
/// Accepts `:` or `-` as the separator of 6 hex pairs; any other format returns `None`.
pub fn magic_packet(mac: &str) -> Option<[u8; 102]> {
    let sep = match (mac.contains(':'), mac.contains('-')) {
        (true, false) => ':',
        (false, true) => '-',
        _ => return None,
    };
    let mut bytes = [0u8; 6];
    let mut parts = mac.split(sep);
    for slot in &mut bytes {
        let part = parts.next()?;
        if part.len() != 2 || !part.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        *slot = u8::from_str_radix(part, 16).ok()?;
    }
    if parts.next().is_some() {
        return None;
    }
    let mut packet = [0xFFu8; 102];
    for i in 0..16 {
        packet[6 + i * 6..6 + (i + 1) * 6].copy_from_slice(&bytes);
    }
    Some(packet)
}

/// Sends a Wake-on-LAN magic packet for `mac` to each address in `targets`.
pub fn send_magic_packet_to(mac: &str, targets: &[SocketAddr]) -> io::Result<usize> {
    let packet = magic_packet(mac).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid MAC address"))?;
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    let _ = socket.set_broadcast(true);
    let mut sent = 0usize;
    let mut last_err: Option<io::Error> = None;
    for target in targets {
        match socket.send_to(&packet, target) {
            Ok(_) => sent += 1,
            Err(err) => last_err = Some(err),
        }
    }
    if sent == 0
        && let Some(err) = last_err
    {
        return Err(err);
    }
    Ok(sent)
}

/// Sends the 102-byte magic packet over UDP (`set_broadcast(true)`) to `255.255.255.255` and `broadcast` on ports `9` and `7`.
pub fn wake(mac: &str, broadcast: &str) -> io::Result<()> {
    let mut addrs: Vec<SocketAddr> = vec![
        SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::BROADCAST, 9)),
        SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::BROADCAST, 7)),
    ];
    if let Ok(bcast) = broadcast.trim().parse::<Ipv4Addr>()
        && bcast != Ipv4Addr::BROADCAST
    {
        addrs.push(SocketAddr::V4(SocketAddrV4::new(bcast, 9)));
        addrs.push(SocketAddr::V4(SocketAddrV4::new(bcast, 7)));
    }
    if let Ok(extra) = std::env::var("CURSIO_WAKE_UDP")
        && let Ok(addr) = extra.trim().parse::<SocketAddr>()
    {
        addrs.push(addr);
    }
    send_magic_packet_to(mac, &addrs).map(|_| ())
}

#[derive(Clone, Debug)]
struct IfCandidate {
    name: String,
    up: bool,
    loopback: bool,
    mac: Option<[u8; 6]>,
    ipv4: Option<Ipv4Addr>,
    broadcast: Option<Ipv4Addr>,
}

fn default_route_ipv4() -> Option<Ipv4Addr> {
    let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    sock.connect((Ipv4Addr::new(1, 1, 1, 1), 80)).ok()?;
    match sock.local_addr().ok()? {
        SocketAddr::V4(v4) if !v4.ip().is_loopback() && !v4.ip().is_unspecified() => Some(*v4.ip()),
        _ => None,
    }
}

#[cfg(target_os = "linux")]
fn linux_default_route_ifname() -> Option<String> {
    let text = std::fs::read_to_string("/proc/net/route").ok()?;
    for line in text.lines().skip(1) {
        let mut fields = line.split_whitespace();
        let iface = fields.next()?;
        let dest = fields.next()?;
        if dest == "00000000" && !iface.is_empty() {
            return Some(iface.to_string());
        }
    }
    None
}

fn is_en_or_eth(name: &str) -> bool {
    name.starts_with("en") || name.starts_with("eth")
}

/// Discovers this machine's main network interface MAC and IPv4 broadcast address via `getifaddrs` without starting any program.
///
/// A Windows PC has no `getifaddrs`: its list of interfaces is the one that `GetAdaptersInfo` gives (`wake::adapters`), which is asked of the system and starts no program
/// either. The choice among them is the same on every system: the interface that the default route leaves by, else the first that has a MAC and a broadcast address.
pub fn local_wake_info() -> Option<WakeInfo> {
    if let Ok(fake) = std::env::var("CURSIO_FAKE_WAKE")
        && let Some((mac, bcast)) = fake.trim().split_once(',')
    {
        let mac = mac.trim();
        let bcast = bcast.trim();
        if magic_packet(mac).is_some() && bcast.parse::<Ipv4Addr>().is_ok() {
            return Some(WakeInfo { mac: mac.to_ascii_lowercase(), broadcast: bcast.to_string() });
        }
    }

    let mut candidates: Vec<IfCandidate> = Vec::new();
    #[cfg(windows)]
    candidates.extend(adapters::candidates());
    #[cfg(unix)]
    unsafe {
        let mut ifap: *mut libc::ifaddrs = std::ptr::null_mut();
        if libc::getifaddrs(&mut ifap) != 0 || ifap.is_null() {
            return None;
        }
        let mut cur = ifap;
        while !cur.is_null() {
            let ifa = &*cur;
            cur = ifa.ifa_next;
            if ifa.ifa_name.is_null() || ifa.ifa_addr.is_null() {
                continue;
            }
            let Ok(name_str) = CStr::from_ptr(ifa.ifa_name).to_str() else {
                continue;
            };
            let flags = ifa.ifa_flags;
            let up = (flags & (libc::IFF_UP as u32)) != 0;
            let loopback = (flags & (libc::IFF_LOOPBACK as u32)) != 0;
            let entry = if let Some(existing) = candidates.iter_mut().find(|c| c.name == name_str) {
                existing.up |= up;
                existing.loopback |= loopback;
                existing
            } else {
                candidates.push(IfCandidate {
                    name: name_str.to_string(),
                    up,
                    loopback,
                    mac: None,
                    ipv4: None,
                    broadcast: None,
                });
                candidates.last_mut().unwrap()
            };

            let family = (*ifa.ifa_addr).sa_family as i32;
            #[cfg(target_os = "macos")]
            if family == libc::AF_LINK {
                let sdl = ifa.ifa_addr as *const libc::sockaddr_dl;
                if (*sdl).sdl_alen == 6 {
                    let nlen = (*sdl).sdl_nlen as usize;
                    let data_ptr = (std::ptr::addr_of!((*sdl).sdl_data) as *const u8).add(nlen);
                    let mut mac = [0u8; 6];
                    std::ptr::copy_nonoverlapping(data_ptr, mac.as_mut_ptr(), 6);
                    if mac != [0u8; 6] {
                        entry.mac = Some(mac);
                    }
                }
            }
            #[cfg(target_os = "linux")]
            if family == libc::AF_PACKET {
                let sll = ifa.ifa_addr as *const libc::sockaddr_ll;
                if (*sll).sll_halen == 6 {
                    let mut mac = [0u8; 6];
                    let data_ptr = std::ptr::addr_of!((*sll).sll_addr) as *const u8;
                    std::ptr::copy_nonoverlapping(data_ptr, mac.as_mut_ptr(), 6);
                    if mac != [0u8; 6] {
                        entry.mac = Some(mac);
                    }
                }
            }
            if family == libc::AF_INET {
                let sin = ifa.ifa_addr as *const libc::sockaddr_in;
                let ip = Ipv4Addr::from(u32::from_be((*sin).sin_addr.s_addr));
                if !ip.is_loopback() && !ip.is_unspecified() && !ip.is_link_local() {
                    let mut bcast: Option<Ipv4Addr> = None;
                    if (flags & (libc::IFF_BROADCAST as u32)) != 0 {
                        #[cfg(not(target_os = "linux"))]
                        let bcast_ptr = ifa.ifa_dstaddr;
                        #[cfg(target_os = "linux")]
                        let bcast_ptr = ifa.ifa_ifu;
                        if !bcast_ptr.is_null() && ((*bcast_ptr).sa_family as i32) == libc::AF_INET {
                            let bsin = bcast_ptr as *const libc::sockaddr_in;
                            let addr = Ipv4Addr::from(u32::from_be((*bsin).sin_addr.s_addr));
                            if !addr.is_unspecified() && !addr.is_loopback() {
                                bcast = Some(addr);
                            }
                        }
                    }
                    if bcast.is_none() && !ifa.ifa_netmask.is_null() && ((*ifa.ifa_netmask).sa_family as i32) == libc::AF_INET {
                        let msin = ifa.ifa_netmask as *const libc::sockaddr_in;
                        let mask = u32::from_be((*msin).sin_addr.s_addr);
                        if mask != 0 && mask != u32::MAX {
                            let calc = Ipv4Addr::from(u32::from(ip) | !mask);
                            if !calc.is_unspecified() && !calc.is_loopback() {
                                bcast = Some(calc);
                            }
                        }
                    }
                    if let Some(bcast) = bcast {
                        entry.ipv4 = Some(ip);
                        entry.broadcast = Some(bcast);
                    }
                }
            }
        }
        libc::freeifaddrs(ifap);
    }

    let valid: Vec<&IfCandidate> = candidates
        .iter()
        .filter(|c| c.up && !c.loopback && c.mac.is_some() && c.broadcast.is_some())
        .collect();
    if valid.is_empty() {
        return None;
    }

    #[cfg(target_os = "linux")]
    if let Some(route_if) = linux_default_route_ifname()
        && let Some(chosen) = valid.iter().copied().find(|c| c.name == route_if)
    {
        return Some(to_wake_info(chosen));
    }

    if let Some(route_ip) = default_route_ipv4()
        && let Some(chosen) = valid
            .iter()
            .copied()
            .find(|c| c.ipv4 == Some(route_ip) && is_en_or_eth(&c.name))
            .or_else(|| valid.iter().copied().find(|c| c.ipv4 == Some(route_ip)))
    {
        return Some(to_wake_info(chosen));
    }

    let chosen = valid
        .iter()
        .copied()
        .find(|c| is_en_or_eth(&c.name))
        .unwrap_or(valid[0]);
    Some(to_wake_info(chosen))
}

fn to_wake_info(cand: &IfCandidate) -> WakeInfo {
    let mac = cand.mac.unwrap_or([0; 6]);
    let bcast = cand.broadcast.unwrap_or(Ipv4Addr::BROADCAST);
    WakeInfo {
        mac: format!(
            "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
            mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]
        ),
        broadcast: bcast.to_string(),
    }
}

/// Runs `cursio wake NAME [--json]`.
pub fn command(args: &[String]) -> i32 {
    let mut json = false;
    let mut name: Option<&str> = None;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            "--help" | "-h" => {
                println!("Usage: cursio wake NAME [--json]");
                return 0;
            }
            other if !other.starts_with('-') && name.is_none() => {
                name = Some(other);
            }
            other => {
                let msg = format!("cursio wake: unknown argument {other}");
                if json {
                    println!("{}", serde_json::json!({ "ok": false, "error": msg }));
                } else {
                    eprintln!("{msg}");
                }
                return 2;
            }
        }
    }
    let Some(machine) = name.map(str::trim).filter(|s| !s.is_empty()) else {
        let msg = "Usage: cursio wake NAME [--json]";
        if json {
            println!("{}", serde_json::json!({ "ok": false, "error": msg }));
        } else {
            eprintln!("{msg}");
        }
        return 2;
    };

    let Some(info) = crate::config::State::wake_for(machine) else {
        let msg = format!("No address known for {machine}: connect to it once while it is awake");
        if json {
            println!(
                "{}",
                serde_json::json!({
                    "ok": false,
                    "machine": machine,
                    "error": msg,
                })
            );
        } else {
            eprintln!("{msg}");
        }
        return 1;
    };

    match wake(&info.mac, &info.broadcast) {
        Ok(()) => {
            mark_sent(machine);
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "ok": true,
                        "machine": machine,
                        "mac": info.mac,
                        "broadcast": info.broadcast,
                        "message": WAKE_SENT_MESSAGE,
                    })
                );
            } else {
                println!("{WAKE_SENT_MESSAGE}");
            }
            0
        }
        Err(err) => {
            let msg = format!("Failed to send wake packet for {machine}: {}", crate::io_words::why(&err));
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "ok": false,
                        "machine": machine,
                        "mac": info.mac,
                        "broadcast": info.broadcast,
                        "error": msg,
                    })
                );
            } else {
                eprintln!("{msg}");
            }
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{self, Outgoing, Reply};
    use std::net::{Ipv4Addr, UdpSocket};
    use std::time::Duration;

    #[test]
    fn magic_packet_accepts_colon_and_dash_macs_and_rejects_bad_inputs() {
        let pkt_colon = magic_packet("aa:bb:cc:dd:ee:ff").expect("colon MAC should parse");
        assert_eq!(pkt_colon.len(), 102);
        assert_eq!(&pkt_colon[..6], &[0xFF; 6]);
        for i in 0..16 {
            assert_eq!(&pkt_colon[6 + i * 6..6 + (i + 1) * 6], &[0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF]);
        }

        let pkt_dash = magic_packet("AA-BB-CC-DD-EE-FF").expect("dash MAC should parse");
        assert_eq!(pkt_colon, pkt_dash);

        // Short, long, non-hex, and mixed-separator strings must return None.
        assert_eq!(magic_packet(""), None);
        assert_eq!(magic_packet("aa:bb:cc:dd:ee"), None);
        assert_eq!(magic_packet("aa:bb:cc:dd:ee:ff:00"), None);
        assert_eq!(magic_packet("aa:bb:cc:dd:ee:f"), None);
        assert_eq!(magic_packet("aa:bb:cc:dd:ee:fff"), None);
        assert_eq!(magic_packet("gg:bb:cc:dd:ee:ff"), None);
        assert_eq!(magic_packet("aa:bb-cc:dd:ee:ff"), None);
        assert_eq!(magic_packet("aabbccddeeff"), None);
    }

    #[test]
    fn send_magic_packet_to_loopback_delivers_exact_102_bytes() {
        let receiver = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        receiver.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let target = receiver.local_addr().unwrap();

        let mac = "12:34:56:78:9a:bc";
        let sent = send_magic_packet_to(mac, &[target]).expect("UDP send to loopback should succeed");
        assert_eq!(sent, 1);

        let mut buf = [0u8; 256];
        let (n, _) = receiver.recv_from(&mut buf).expect("loopback socket should receive packet");
        assert_eq!(n, 102);
        assert_eq!(&buf[..102], &magic_packet(mac).unwrap()[..]);
    }

    #[test]
    fn local_wake_info_finds_valid_interface_or_none_without_panicking() {
        if let Some(info) = local_wake_info() {
            assert!(
                magic_packet(&info.mac).is_some(),
                "MAC from local_wake_info must be 6 hex pairs: {:?}",
                info.mac
            );
            assert_ne!(info.mac, "00:00:00:00:00:00");
            let bcast: Ipv4Addr = info.broadcast.parse().expect("broadcast must be a valid IPv4 address");
            assert!(!bcast.is_loopback(), "broadcast must not be loopback: {bcast}");
            assert!(!bcast.is_unspecified(), "broadcast must not be 0.0.0.0");
        }
    }

    #[test]
    fn welcome_round_trips_wake_info_and_tolerates_older_welcome_without_it() {
        let without = Reply::Welcome {
            version: wire::VERSION,
            server_id: 42,
            pid: 100,
            panes: Vec::new(),
            chat_tokens: true,
            parent_panes: Vec::new(),
            plugins: false,
            manager: false,
            wake: None,
            park: false,
            reads: Vec::new(),
            build: None,
        };
        let bytes_without = wire::control(&without);
        assert!(
            !String::from_utf8_lossy(&bytes_without).contains("\"wake\""),
            "wake: None must be omitted in JSON"
        );
        let Outgoing::Reply(decoded_without) = wire::read_raw(&mut &bytes_without[..]).unwrap().into_outgoing().unwrap() else {
            panic!("expected reply");
        };
        assert_eq!(decoded_without, without);

        let info = WakeInfo { mac: "aa:bb:cc:dd:ee:ff".into(), broadcast: "192.168.1.255".into() };
        let with = Reply::Welcome {
            version: wire::VERSION,
            server_id: 42,
            pid: 100,
            panes: Vec::new(),
            chat_tokens: true,
            parent_panes: Vec::new(),
            plugins: true,
            manager: false,
            wake: Some(info.clone()),
            park: false,
            reads: Vec::new(),
            build: None,
        };
        let bytes_with = wire::control(&with);
        assert!(String::from_utf8_lossy(&bytes_with).contains("\"aa:bb:cc:dd:ee:ff\""));
        let Outgoing::Reply(decoded_with) = wire::read_raw(&mut &bytes_with[..]).unwrap().into_outgoing().unwrap() else {
            panic!("expected reply");
        };
        assert_eq!(decoded_with, with);

        let old_json = br#"{"Welcome":{"version":2,"server_id":7,"pid":1,"panes":[]}}"#;
        let Reply::Welcome { wake, .. } = serde_json::from_slice(old_json).unwrap() else {
            panic!("expected Welcome");
        };
        assert_eq!(wake, None);
    }

    #[test]
    fn state_persists_and_reloads_wake_map_by_machine_name() {
        let dir = std::env::temp_dir().join(format!("cursio-wake-state-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("state.json");

        assert_eq!(crate::config::State::wake_from(&path, "box"), None);
        let info = WakeInfo { mac: "aa:bb:cc:dd:ee:ff".into(), broadcast: "192.168.1.255".into() };
        crate::config::State::remember_wake_in(&path, "box", info.clone());
        assert_eq!(crate::config::State::wake_from(&path, "box"), Some(info.clone()));

        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(raw.contains("\"wake\""), "state.json must contain wake map: {raw}");
        assert!(raw.contains("\"aa:bb:cc:dd:ee:ff\""));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
