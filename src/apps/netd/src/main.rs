#![no_std]
#![no_main]

use cube_syscall as sys;
use smoltcp::iface::{Config, Interface, SocketSet, SocketStorage};
use smoltcp::phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken};
use smoltcp::socket::{icmp, udp};
use smoltcp::time::Instant;
use smoltcp::wire::{
    EthernetAddress, HardwareAddress, Icmpv4Packet, Icmpv4Repr, IpAddress, IpCidr, Ipv4Address,
};

const DNS: Ipv4Address = Ipv4Address::new(10, 0, 2, 3);
const GATEWAY: Ipv4Address = Ipv4Address::new(10, 0, 2, 2);
const IDENT: u16 = 0x1234;

struct CubeRx {
    frame: [u8; 2048],
    len: usize,
}

impl RxToken for CubeRx {
    fn consume<R, F>(mut self, f: F) -> R
    where
        F: FnOnce(&mut [u8]) -> R,
    {
        f(&mut self.frame[..self.len])
    }
}

struct CubeTx;

impl TxToken for CubeTx {
    fn consume<R, F>(self, len: usize, f: F) -> R
    where
        F: FnOnce(&mut [u8]) -> R,
    {
        let mut frame = [0u8; 2048];
        let result = f(&mut frame[..len]);
        sys::net::send(&frame[..len]);
        result
    }
}

struct CubePhy;

impl Device for CubePhy {
    type RxToken<'a> = CubeRx;
    type TxToken<'a> = CubeTx;

    fn receive(&mut self, _timestamp: Instant) -> Option<(Self::RxToken<'_>, Self::TxToken<'_>)> {
        let mut frame = [0u8; 2048];
        let len = sys::net::receive(&mut frame);
        if len == 0 {
            None
        } else {
            Some((CubeRx { frame, len }, CubeTx))
        }
    }

    fn transmit(&mut self, _timestamp: Instant) -> Option<Self::TxToken<'_>> {
        Some(CubeTx)
    }

    fn capabilities(&self) -> DeviceCapabilities {
        let mut caps = DeviceCapabilities::default();
        caps.medium = Medium::Ethernet;
        caps.max_transmission_unit = 1500;
        caps
    }
}

fn be16(bytes: &[u8]) -> u16 {
    u16::from_be_bytes([bytes[0], bytes[1]])
}

fn ip_text(ip: &[u8], out: &mut [u8]) -> usize {
    let mut n = 0;
    for (i, byte) in ip.iter().enumerate() {
        if i > 0 && n < out.len() {
            out[n] = b'.';
            n += 1;
        }
        let mut value = *byte;
        if value >= 100 && n + 3 <= out.len() {
            out[n] = b'0' + value / 100;
            value %= 100;
            n += 1;
        }
        if value >= 10 && n + 2 <= out.len() {
            out[n] = b'0' + value / 10;
            value %= 10;
            n += 1;
        }
        if n < out.len() {
            out[n] = b'0' + value;
            n += 1;
        }
    }
    n
}

fn parse_ip(host: &[u8]) -> Option<[u8; 4]> {
    let mut ip = [0u8; 4];
    let mut part = 0usize;
    let mut value: u16 = 0;
    let mut digits = 0;
    for &byte in host {
        if byte.is_ascii_digit() {
            value = value * 10 + (byte - b'0') as u16;
            digits += 1;
            if digits > 3 || value > 255 {
                return None;
            }
        } else if byte == b'.' && digits > 0 {
            ip[part] = value as u8;
            part += 1;
            if part == 4 {
                return None;
            }
            value = 0;
            digits = 0;
        } else {
            return None;
        }
    }
    if digits == 0 || part != 3 {
        return None;
    }
    ip[3] = value as u8;
    Some(ip)
}

fn dns_query(id: u16, host: &[u8], out: &mut [u8]) -> Option<usize> {
    if out.len() < 12 + host.len() + 8 {
        return None;
    }
    out[..2].copy_from_slice(&id.to_be_bytes());
    out[2..4].copy_from_slice(&[0x01, 0x00]);
    out[4..6].copy_from_slice(&[0x00, 0x01]);
    let mut off = 12;
    for part in host.split(|&b| b == b'.') {
        if part.is_empty() || part.len() > 63 {
            return None;
        }
        out[off] = part.len() as u8;
        off += 1;
        out[off..off + part.len()].copy_from_slice(part);
        off += part.len();
    }
    out[off] = 0;
    off += 1;
    out[off..off + 4].copy_from_slice(&[0x00, 0x01, 0x00, 0x01]);
    off += 4;
    Some(off)
}

fn dns_answer(packet: &[u8], id: u16) -> Option<[u8; 4]> {
    if packet.len() < 12 || be16(&packet[..2]) != id || be16(&packet[6..8]) == 0 {
        return None;
    }
    let mut off = 12;
    loop {
        if off >= packet.len() {
            return None;
        }
        let len = packet[off] as usize;
        if len == 0 {
            off += 1;
            break;
        }
        off += 1 + len;
    }
    off += 4;
    for _ in 0..be16(&packet[6..8]) {
        if off >= packet.len() {
            return None;
        }
        if packet[off] & 0xC0 == 0xC0 {
            off += 2;
        } else {
            loop {
                if off >= packet.len() {
                    return None;
                }
                let len = packet[off] as usize;
                if len == 0 {
                    off += 1;
                    break;
                }
                off += 1 + len;
            }
        }
        if off + 10 > packet.len() {
            return None;
        }
        let kind = be16(&packet[off..off + 2]);
        let class = be16(&packet[off + 2..off + 4]);
        let rdlen = be16(&packet[off + 8..off + 10]) as usize;
        off += 10;
        if kind == 1 && class == 1 && rdlen == 4 && off + 4 <= packet.len() {
            let mut ip = [0u8; 4];
            ip.copy_from_slice(&packet[off..off + 4]);
            return Some(ip);
        }
        off += rdlen;
    }
    None
}

fn publish(line: &[u8]) {
    sys::net::publish_result(line);
}

#[no_mangle]
pub extern "C" fn _start() -> ! {
    if !sys::net::init() {
        sys::write(sys::STDERR, b"[netd] no e1000 controller\n");
        sys::exit(1);
    }
    let mac = sys::net::mac().unwrap_or([0; 6]);

    let config = Config::new(HardwareAddress::Ethernet(EthernetAddress(mac)));
    let mut device = CubePhy;
    let mut iface = Interface::new(config, &mut device, Instant::ZERO);
    iface.update_ip_addrs(|addrs| {
        addrs.push(IpCidr::new(IpAddress::v4(10, 0, 2, 15), 24)).unwrap();
    });
    iface
        .routes_mut()
        .add_default_ipv4_route(GATEWAY)
        .unwrap();

    let mut udp_meta_rx = [udp::PacketMetadata::EMPTY; 2];
    let mut udp_data_rx = [0u8; 512];
    let mut udp_meta_tx = [udp::PacketMetadata::EMPTY; 2];
    let mut udp_data_tx = [0u8; 512];
    let mut dns = udp::Socket::new(
        udp::PacketBuffer::new(&mut udp_meta_rx[..], &mut udp_data_rx[..]),
        udp::PacketBuffer::new(&mut udp_meta_tx[..], &mut udp_data_tx[..]),
    );
    let mut icmp_meta_rx = [icmp::PacketMetadata::EMPTY; 2];
    let mut icmp_data_rx = [0u8; 256];
    let mut icmp_meta_tx = [icmp::PacketMetadata::EMPTY; 2];
    let mut icmp_data_tx = [0u8; 256];
    let mut ping = icmp::Socket::new(
        icmp::PacketBuffer::new(&mut icmp_meta_rx[..], &mut icmp_data_rx[..]),
        icmp::PacketBuffer::new(&mut icmp_meta_tx[..], &mut icmp_data_tx[..]),
    );

    let mut storage = [SocketStorage::EMPTY; 4];
    let mut sockets = SocketSet::new(&mut storage[..]);
    let dns_handle = sockets.add(dns);
    let ping_handle = sockets.add(ping);

    sys::write(sys::STDOUT, b"[netd] 10.0.2.15/24 ready\n");
    let mut command = [0u8; 256];
    loop {
        let len = sys::net::take_request(&mut command);
        if len == 0 {
            core::hint::spin_loop();
            continue;
        }
        let request = &command[..len];
        let Some(host) = request.strip_prefix(b"ping ") else {
            publish(b"netd: unknown command\n");
            continue;
        };
        let host = host
            .iter()
            .position(|&b| b == 0 || b == b'\n' || b == b'\r')
            .map(|end| &host[..end])
            .unwrap_or(host);

        let mut answer_ip = parse_ip(host);
        if answer_ip.is_none() {
            let dns_socket = sockets.get_mut::<udp::Socket>(dns_handle);
            if !dns_socket.is_open() {
                dns_socket.bind(0x1234u16).unwrap();
            }
            let mut query = [0u8; 256];
            let Some(query_len) = dns_query(0x4242, host, &mut query) else {
                publish(b"PING: host name too long\n");
                continue;
            };
            dns_socket
                .send_slice(&query[..query_len], (IpAddress::v4(10, 0, 2, 3), 53u16))
                .unwrap();

            let deadline = sys::uptime_ms() + 3000;
            while sys::uptime_ms() < deadline {
                iface.poll(Instant::from_millis(sys::uptime_ms() as i64), &mut device, &mut sockets);
                let socket = sockets.get_mut::<udp::Socket>(dns_handle);
                if socket.can_recv() {
                    let mut reply = [0u8; 512];
                    if let Ok((n, _)) = socket.recv_slice(&mut reply) {
                        if let Some(ip) = dns_answer(&reply[..n], 0x4242) {
                            answer_ip = Some(ip);
                            break;
                        }
                    }
                }
                core::hint::spin_loop();
            }
        }
        let Some(ip) = answer_ip else {
            publish(b"PING: DNS resolution failed\n");
            continue;
        };

        let socket = sockets.get_mut::<icmp::Socket>(ping_handle);
        if !socket.is_open() {
            socket.bind(icmp::Endpoint::Ident(IDENT)).unwrap();
        }
        let payload = [0xAAu8; 32];
        let repr = Icmpv4Repr::EchoRequest {
            ident: IDENT,
            seq_no: 1,
            data: &payload,
        };
        let caps = device.capabilities().checksum;
        if let Ok(buf) = socket.send(repr.buffer_len(), IpAddress::v4(ip[0], ip[1], ip[2], ip[3])) {
            repr.emit(&mut Icmpv4Packet::new_unchecked(buf), &caps);
        }
        let sent_at = sys::uptime_ms();
        let deadline = sys::uptime_ms() + 5000;
        let mut reply_ms = None;
        while sys::uptime_ms() < deadline {
            iface.poll(Instant::from_millis(sys::uptime_ms() as i64), &mut device, &mut sockets);
            let socket = sockets.get_mut::<icmp::Socket>(ping_handle);
            if socket.can_recv() {
                if let Ok((data, _)) = socket.recv() {
                    if let Ok(packet) = Icmpv4Packet::new_checked(data) {
                        if let Ok(Icmpv4Repr::EchoReply { seq_no, .. }) =
                            Icmpv4Repr::parse(&packet, &caps)
                        {
                            if seq_no == 1 {
                                reply_ms = Some(sys::uptime_ms().saturating_sub(sent_at));
                                break;
                            }
                        }
                    }
                }
            }
            core::hint::spin_loop();
        }

        let mut line = [0u8; 256];
        let mut n = 0;
        for part in [b"PING " as &[u8], host, b" (" as &[u8]].iter() {
            for &b in part.iter() {
                if n < line.len() {
                    line[n] = b;
                    n += 1;
                }
            }
        }
        n += ip_text(&ip, &mut line[n..]);
        if let Some(ms) = reply_ms {
            for part in [b"): time=" as &[u8]].iter() {
                for &b in part.iter() {
                    if n < line.len() {
                        line[n] = b;
                        n += 1;
                    }
                }
            }
            let mut digits = [0u8; 10];
            let mut i = digits.len();
            let mut value = ms;
            if value == 0 {
                i -= 1;
                digits[i] = b'0';
            } else {
                while value > 0 && i > 0 {
                    i -= 1;
                    digits[i] = b'0' + (value % 10) as u8;
                    value /= 10;
                }
            }
            for &b in &digits[i..] {
                if n < line.len() {
                    line[n] = b;
                    n += 1;
                }
            }
            if n < line.len() {
                line[n] = b'\n';
                n += 1;
            }
        } else {
            for part in [b"): timeout\n" as &[u8]].iter() {
                for &b in part.iter() {
                    if n < line.len() {
                        line[n] = b;
                        n += 1;
                    }
                }
            }
        }
        publish(&line[..n]);
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    sys::write(sys::STDERR, b"[netd] panic\n");
    sys::exit(1)
}
