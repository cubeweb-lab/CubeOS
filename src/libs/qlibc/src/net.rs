// Сетевой слой POSIX: адреса, netdb и сокеты (sys/socket.h, netdb.h, arpa/inet.h).
//
// В ядре CubeOS пока нет сокетных системных вызовов, поэтому AF_INET, AF_INET6 и
// AF_UNIX реализованы как внутрипроцессный loopback (обмен через кольцевые буферы).
// Соединения с внешними адресами завершаются ошибкой ENETUNREACH — для реального
// интернета нужен драйвер NIC и маршрутизация в ядре.
// Редактировал: CubeDev

use core::sync::atomic::{AtomicBool, Ordering};

use crate::errno::*;
use crate::stdlib::{calloc, free, malloc};
use crate::string::{memcpy, memset, strlen};

// ---------------------------------------------------------------- Константы

pub const AF_UNSPEC: u16 = 0;
pub const AF_UNIX: u16 = 1;
pub const AF_INET: u16 = 2;
pub const AF_INET6: u16 = 10;

pub const SOCK_STREAM: i32 = 1;
pub const SOCK_DGRAM: i32 = 2;
pub const SOCK_RAW: i32 = 3;

pub const SOCK_NONBLOCK: i32 = 0o4000;
pub const SOCK_CLOEXEC: i32 = 0o2000000;

pub const SOL_SOCKET: i32 = 1;
pub const SO_REUSEADDR: i32 = 2;
pub const SO_ERROR: i32 = 4;
pub const SO_TYPE: i32 = 3;
pub const SO_SNDBUF: i32 = 7;
pub const SO_RCVBUF: i32 = 8;
pub const SO_LINGER: i32 = 13;
pub const SO_RCVTIMEO: i32 = 20;
pub const SO_SNDTIMEO: i32 = 21;

pub const MSG_OOB: i32 = 1;
pub const MSG_PEEK: i32 = 2;
pub const MSG_DONTROUTE: i32 = 4;
pub const MSG_WAITALL: i32 = 0x100;
pub const MSG_NOSIGNAL: i32 = 0x4000;

pub const SHUT_RD: i32 = 0;
pub const SHUT_WR: i32 = 1;
pub const SHUT_RDWR: i32 = 2;

pub const IPPROTO_IP: i32 = 0;
pub const IPPROTO_ICMP: i32 = 1;
pub const IPPROTO_TCP: i32 = 6;
pub const IPPROTO_UDP: i32 = 17;
pub const IPPROTO_IPV6: i32 = 41;

pub const HOST_NOT_FOUND: i32 = 1;
pub const TRY_AGAIN: i32 = 2;
pub const NO_RECOVERY: i32 = 3;
pub const NO_DATA: i32 = 4;

pub const EAI_BADFLAGS: i32 = -1;
pub const EAI_NONAME: i32 = -2;
pub const EAI_AGAIN: i32 = -3;
pub const EAI_FAIL: i32 = -4;
pub const EAI_NODATA: i32 = -5;
pub const EAI_FAMILY: i32 = -6;
pub const EAI_SOCKTYPE: i32 = -7;
pub const EAI_SERVICE: i32 = -8;
pub const EAI_MEMORY: i32 = -10;
pub const EAI_SYSTEM: i32 = -11;
pub const EAI_OVERFLOW: i32 = -12;

pub const AI_PASSIVE: i32 = 0x0001;
pub const AI_CANONNAME: i32 = 0x0002;
pub const AI_NUMERICHOST: i32 = 0x0004;
pub const AI_V4MAPPED: i32 = 0x0008;
pub const AI_ALL: i32 = 0x0010;
pub const AI_ADDRCONFIG: i32 = 0x0020;
pub const AI_NUMERICSERV: i32 = 0x0400;

pub const NI_NUMERICHOST: i32 = 1;
pub const NI_NUMERICSERV: i32 = 2;
pub const NI_NOFQDN: i32 = 4;
pub const NI_NAMEREQD: i32 = 8;
pub const NI_DGRAM: i32 = 16;

// ---------------------------------------------------------------- C-структуры

#[repr(C)]
#[derive(Clone, Copy)]
pub struct InAddr {
    pub s_addr: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct In6Addr {
    pub s6_addr: [u8; 16],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SockAddrIn {
    pub sin_family: u16,
    pub sin_port: u16,
    pub sin_addr: InAddr,
    pub sin_zero: [u8; 8],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SockAddrIn6 {
    pub sin6_family: u16,
    pub sin6_port: u16,
    pub sin6_flowinfo: u32,
    pub sin6_addr: In6Addr,
    pub sin6_scope_id: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SockAddrUn {
    pub sun_family: u16,
    pub sun_path: [u8; 108],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct AddrInfo {
    pub ai_flags: i32,
    pub ai_family: i32,
    pub ai_socktype: i32,
    pub ai_protocol: i32,
    pub ai_addrlen: u32,
    pub ai_addr: *mut u8,
    pub ai_canonname: *mut u8,
    pub ai_next: *mut AddrInfo,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct HostEnt {
    pub h_name: *mut u8,
    pub h_aliases: *mut *mut u8,
    pub h_addrtype: i32,
    pub h_length: i32,
    pub h_addr_list: *mut *mut u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ServEnt {
    pub s_name: *mut u8,
    pub s_aliases: *mut *mut u8,
    pub s_port: i32,
    pub s_proto: *mut u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ProtoEnt {
    pub p_name: *mut u8,
    pub p_aliases: *mut *mut u8,
    pub p_proto: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Iovec {
    pub iov_base: *mut u8,
    pub iov_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MsgHdr {
    pub msg_name: *mut u8,
    pub msg_namelen: u32,
    pub msg_iov: *mut Iovec,
    pub msg_iovlen: usize,
    pub msg_control: *mut u8,
    pub msg_controllen: usize,
    pub msg_flags: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PollFd {
    pub fd: i32,
    pub events: i16,
    pub revents: i16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TimeVal {
    pub tv_sec: i64,
    pub tv_usec: i64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TimeSpec {
    pub tv_sec: i64,
    pub tv_nsec: i64,
}

#[cfg_attr(target_os = "none", no_mangle)]
pub static mut h_errno: i32 = 0;

// ---------------------------------------------------------------- Базовые помощники

unsafe fn cstr_eq(p: *const u8, lit: &[u8]) -> bool {
    if p.is_null() {
        return false;
    }
    let mut i = 0;
    while i < lit.len() {
        if *p.add(i) != lit[i] {
            return false;
        }
        i += 1;
    }
    *p.add(lit.len()) == 0
}

unsafe fn copy_cstr(dst: *mut u8, src: &[u8], size: usize) -> bool {
    if src.len() + 1 > size {
        return false;
    }
    memcpy(dst, src.as_ptr(), src.len());
    *dst.add(src.len()) = 0;
    true
}

fn c_bytes(p: *const u8) -> &'static [u8] {
    unsafe {
        if p.is_null() {
            return &[];
        }
        core::slice::from_raw_parts(p, strlen(p))
    }
}

fn sleep_ms(ms: u64) {
    #[cfg(target_os = "none")]
    unsafe {
        let ts = crate::time::TimeSpec {
            tv_sec: (ms / 1000) as i64,
            tv_nsec: ((ms % 1000) * 1_000_000) as i64,
        };
        let _ = crate::time::nanosleep(&ts, core::ptr::null_mut());
    }
    #[cfg(not(target_os = "none"))]
    {
        let _ = ms;
        core::hint::spin_loop();
    }
}

// ---------------------------------------------------------------- IPv4/IPv6

fn parse_dec(s: &[u8], pos: &mut usize) -> Option<u32> {
    let start = *pos;
    let mut val: u32 = 0;
    let mut digits = 0;
    while *pos < s.len() && s[*pos].is_ascii_digit() {
        val = val * 10 + (s[*pos] - b'0') as u32;
        if val > 255 {
            return None;
        }
        *pos += 1;
        digits += 1;
    }
    if *pos == start || digits > 3 {
        return None;
    }
    Some(val)
}

/// Разбирает строгий IPv4 "a.b.c.d" в байты сетевого порядка.
fn parse_ipv4(s: &[u8]) -> Option<[u8; 4]> {
    let mut out = [0u8; 4];
    let mut pos = 0usize;
    for i in 0..4 {
        if i > 0 {
            if pos >= s.len() || s[pos] != b'.' {
                return None;
            }
            pos += 1;
        }
        out[i] = parse_dec(s, &mut pos)? as u8;
    }
    if pos != s.len() {
        return None;
    }
    Some(out)
}

/// Разбирает IPv4 с сокращениями a, a.b, a.b.c и a.b.c.d (как inet_aton).
fn parse_ipv4_short(s: &[u8]) -> Option<[u8; 4]> {
    let mut parts = [0u32; 4];
    let mut count = 0usize;
    let mut pos = 0usize;
    while pos < s.len() {
        let mut v: u64 = 0;
        let start = pos;
        while pos < s.len() && s[pos].is_ascii_digit() {
            v = v * 10 + (s[pos] - b'0') as u64;
            if v > 0xffff_ffff {
                return None;
            }
            pos += 1;
        }
        if pos == start || count == 4 {
            return None;
        }
        parts[count] = v as u32;
        count += 1;
        if pos < s.len() {
            if s[pos] != b'.' {
                return None;
            }
            pos += 1;
        }
    }
    match count {
        1 => Some(parts[0].to_be_bytes()),
        2 => {
            if parts[0] > 0xff || parts[1] > 0xff_ffff {
                return None;
            }
            let v = (parts[0] << 24) | parts[1];
            Some(v.to_be_bytes())
        }
        3 => {
            if parts[0] > 0xff || parts[1] > 0xff || parts[2] > 0xffff {
                return None;
            }
            let v = (parts[0] << 24) | (parts[1] << 16) | parts[2];
            Some(v.to_be_bytes())
        }
        4 => {
            if parts.iter().any(|p| *p > 0xff) {
                return None;
            }
            Some([parts[0] as u8, parts[1] as u8, parts[2] as u8, parts[3] as u8])
        }
        _ => None,
    }
}

fn hex_val(c: u8) -> Option<u16> {
    match c {
        b'0'..=b'9' => Some((c - b'0') as u16),
        b'a'..=b'f' => Some((c - b'a' + 10) as u16),
        b'A'..=b'F' => Some((c - b'A' + 10) as u16),
        _ => None,
    }
}

/// Разбирает список групп IPv6 (без "::"), поддерживая IPv4-хвост.
fn parse_v6_groups(part: &[u8], out: &mut [u16], allow_v4: bool) -> Option<usize> {
    if part.is_empty() {
        return Some(0);
    }
    let mut n = 0usize;
    let mut pos = 0usize;
    loop {
        // IPv4-хвост
        if part[pos..].contains(&b'.') {
            if !allow_v4 {
                return None;
            }
            let v4 = parse_ipv4(&part[pos..])?;
            if n + 2 > out.len() {
                return None;
            }
            out[n] = ((v4[0] as u16) << 8) | v4[1] as u16;
            out[n + 1] = ((v4[2] as u16) << 8) | v4[3] as u16;
            n += 2;
            return Some(n);
        }
        let start = pos;
        let mut val: u32 = 0;
        while pos < part.len() && part[pos] != b':' {
            let h = hex_val(part[pos])?;
            val = val * 16 + h as u32;
            if val > 0xffff {
                return None;
            }
            pos += 1;
        }
        if pos == start || n == out.len() {
            return None;
        }
        out[n] = val as u16;
        n += 1;
        if pos == part.len() {
            break;
        }
        pos += 1; // пропускаем ':'
        if pos == part.len() {
            return None;
        }
    }
    Some(n)
}

fn parse_ipv6(s: &[u8]) -> Option<[u8; 16]> {
    if s.is_empty() {
        return None;
    }
    let mut groups = [0u16; 8];
    let dbl = (0..s.len().saturating_sub(1)).find(|&i| s[i] == b':' && s[i + 1] == b':');
    if let Some(pos) = dbl {
        let left = &s[..pos];
        let right = &s[pos + 2..];
        let ln = parse_v6_groups(left, &mut groups, false)?;
        let mut right_groups = [0u16; 8];
        let rn = parse_v6_groups(right, &mut right_groups, true)?;
        if ln + rn > 7 {
            return None;
        }
        let mut result = [0u16; 8];
        result[..ln].copy_from_slice(&groups[..ln]);
        result[8 - rn..].copy_from_slice(&right_groups[..rn]);
        groups = result;
    } else {
        let n = parse_v6_groups(s, &mut groups, true)?;
        if n != 8 {
            return None;
        }
    }
    let mut out = [0u8; 16];
    for i in 0..8 {
        out[i * 2] = (groups[i] >> 8) as u8;
        out[i * 2 + 1] = groups[i] as u8;
    }
    Some(out)
}

fn format_ipv4(addr: &[u8; 4], dst: &mut [u8]) -> usize {
    let mut n = 0usize;
    for i in 0..4 {
        if i > 0 {
            dst[n] = b'.';
            n += 1;
        }
        let mut v = addr[i];
        if v >= 100 {
            dst[n] = b'0' + v / 100;
            n += 1;
            v %= 100;
        }
        if v >= 10 || addr[i] >= 100 {
            dst[n] = b'0' + v / 10;
            n += 1;
            v %= 10;
        }
        dst[n] = b'0' + v;
        n += 1;
    }
    n
}

fn format_ipv6(addr: &[u8; 16], dst: &mut [u8]) -> usize {
    let mut groups = [0u16; 8];
    for i in 0..8 {
        groups[i] = ((addr[i * 2] as u16) << 8) | addr[i * 2 + 1] as u16;
    }
    // Ищем самую длинную последовательность нулей.
    let (mut best_start, mut best_len) = (0usize, 0usize);
    let mut i = 0usize;
    while i < 8 {
        if groups[i] == 0 {
            let start = i;
            while i < 8 && groups[i] == 0 {
                i += 1;
            }
            if i - start > best_len {
                best_start = start;
                best_len = i - start;
            }
        } else {
            i += 1;
        }
    }
    if best_len < 2 {
        best_len = 0;
    }

    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut n = 0usize;
    let mut g = 0usize;
    while g < 8 {
        if best_len > 0 && g == best_start {
            dst[n] = b':';
            dst[n + 1] = b':';
            n += 2;
            g += best_len;
            if g == 8 {
                break;
            }
            continue;
        }
        if n > 0 && dst[n - 1] != b':' {
            dst[n] = b':';
            n += 1;
        }
        let mut started = false;
        for shift in [12, 8, 4, 0] {
            let nib = ((groups[g] >> shift) & 0xf) as usize;
            if nib != 0 || started || shift == 0 {
                dst[n] = HEX[nib];
                n += 1;
                started = true;
            }
        }
        g += 1;
    }
    n
}

fn is_loopback_v4(addr: &[u8; 16]) -> bool {
    addr[0] == 127
}

fn is_loopback_v6(addr: &[u8; 16]) -> bool {
    let mut ok = true;
    for i in 0..15 {
        if addr[i] != 0 {
            ok = false;
        }
    }
    ok && addr[15] == 1
}

fn addr_is_any(family: u16, addr: &[u8; 16]) -> bool {
    match family {
        AF_INET => addr[0] == 0 && addr[1] == 0 && addr[2] == 0 && addr[3] == 0,
        AF_INET6 => addr.iter().all(|b| *b == 0),
        _ => false,
    }
}

fn addr_eq(family: u16, a: &[u8; 16], b: &[u8; 16]) -> bool {
    match family {
        AF_INET => a[..4] == b[..4],
        AF_INET6 => a == b,
        _ => true,
    }
}

// ---------------------------------------------------------------- inet_*

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn inet_aton(cp: *const u8, inp: *mut InAddr) -> i32 {
    if cp.is_null() || inp.is_null() {
        set_errno(EFAULT);
        return 0;
    }
    match parse_ipv4_short(c_bytes(cp)) {
        Some(bytes) => {
            (*inp).s_addr = u32::from_ne_bytes(bytes);
            1
        }
        None => 0,
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn inet_addr(cp: *const u8) -> u32 {
    let mut a = InAddr { s_addr: 0 };
    if inet_aton(cp, &mut a) == 1 {
        a.s_addr
    } else {
        0xffff_ffff
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn inet_ntoa(in_addr: InAddr) -> *mut u8 {
    static mut BUF: [u8; 16] = [0; 16];
    let bytes = in_addr.s_addr.to_ne_bytes();
    let n = format_ipv4(&bytes, &mut BUF);
    BUF[n] = 0;
    BUF.as_mut_ptr()
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn inet_pton(af: i32, src: *const u8, dst: *mut u8) -> i32 {
    if src.is_null() || dst.is_null() {
        set_errno(EFAULT);
        return -1;
    }
    let text = c_bytes(src);
    match af as u16 {
        AF_INET => match parse_ipv4(text) {
            Some(bytes) => {
                memcpy(dst, bytes.as_ptr(), 4);
                1
            }
            None => 0,
        },
        AF_INET6 => match parse_ipv6(text) {
            Some(bytes) => {
                memcpy(dst, bytes.as_ptr(), 16);
                1
            }
            None => 0,
        },
        _ => {
            set_errno(EAFNOSUPPORT);
            -1
        }
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn inet_ntop(
    af: i32,
    src: *const u8,
    dst: *mut u8,
    size: u32,
) -> *const u8 {
    if src.is_null() || dst.is_null() {
        set_errno(EFAULT);
        return core::ptr::null();
    }
    let mut tmp = [0u8; 64];
    let n = match af as u16 {
        AF_INET => {
            let mut a = [0u8; 4];
            memcpy(a.as_mut_ptr(), src, 4);
            format_ipv4(&a, &mut tmp)
        }
        AF_INET6 => {
            let mut a = [0u8; 16];
            memcpy(a.as_mut_ptr(), src, 16);
            format_ipv6(&a, &mut tmp)
        }
        _ => {
            set_errno(EAFNOSUPPORT);
            return core::ptr::null();
        }
    };
    if size as usize <= n {
        set_errno(ENOSPC);
        return core::ptr::null();
    }
    memcpy(dst, tmp.as_ptr(), n);
    *dst.add(n) = 0;
    dst
}

// ---------------------------------------------------------------- sockaddr <-> Endpoint

#[derive(Clone, Copy)]
pub struct Endpoint {
    pub port: u16,
    pub addr: [u8; 16],
    pub path: [u8; 108],
    pub path_len: u8,
}

impl Endpoint {
    const fn new() -> Self {
        Self {
            port: 0,
            addr: [0; 16],
            path: [0; 108],
            path_len: 0,
        }
    }
}

unsafe fn parse_sockaddr(addr: *const u8, len: u32) -> Option<(u16, Endpoint)> {
    if addr.is_null() || len < 2 {
        return None;
    }
    let family = core::ptr::read_unaligned(addr as *const u16);
    let mut ep = Endpoint::new();
    match family {
        AF_INET => {
            if len < 16 {
                return None;
            }
            ep.port = u16::from_be(core::ptr::read_unaligned(addr.add(2) as *const u16));
            memcpy(ep.addr.as_mut_ptr(), addr.add(4), 4);
            Some((AF_INET, ep))
        }
        AF_INET6 => {
            if len < 28 {
                return None;
            }
            ep.port = u16::from_be(core::ptr::read_unaligned(addr.add(2) as *const u16));
            memcpy(ep.addr.as_mut_ptr(), addr.add(8), 16);
            Some((AF_INET6, ep))
        }
        AF_UNIX => {
            let max = (len as usize - 2).min(108);
            let mut n = 0usize;
            while n < max && *addr.add(2 + n) != 0 {
                ep.path[n] = *addr.add(2 + n);
                n += 1;
            }
            ep.path_len = n as u8;
            Some((AF_UNIX, ep))
        }
        _ => {
            set_errno(EAFNOSUPPORT);
            None
        }
    }
}

unsafe fn write_sockaddr(
    dst: *mut u8,
    cap: *mut u32,
    family: u16,
    ep: &Endpoint,
) -> i32 {
    let need: u32 = match family {
        AF_INET => 16,
        AF_INET6 => 28,
        AF_UNIX => 2 + ep.path_len as u32,
        _ => {
            set_errno(EAFNOSUPPORT);
            return -1;
        }
    };
    if !cap.is_null() {
        if !dst.is_null() && *cap < need {
            *cap = need;
            set_errno(EINVAL);
            return -1;
        }
        *cap = need;
    }
    if dst.is_null() {
        return 0;
    }
    memset(dst, 0, need as usize);
    core::ptr::write_unaligned(dst as *mut u16, family);
    match family {
        AF_INET => {
            core::ptr::write_unaligned(dst.add(2) as *mut u16, ep.port.to_be());
            memcpy(dst.add(4), ep.addr.as_ptr(), 4);
        }
        AF_INET6 => {
            core::ptr::write_unaligned(dst.add(2) as *mut u16, ep.port.to_be());
            memcpy(dst.add(8), ep.addr.as_ptr(), 16);
        }
        AF_UNIX => {
            memcpy(dst.add(2), ep.path.as_ptr(), ep.path_len as usize);
        }
        _ => {}
    }
    0
}

// ---------------------------------------------------------------- Кольцевые буферы

const RING_CAP: usize = 2048;
const DG_HDR: usize = 24;

#[derive(Clone, Copy)]
struct Ring {
    buf: [u8; RING_CAP],
    head: usize,
    len: usize,
}

impl Ring {
    const fn new() -> Self {
        Self {
            buf: [0; RING_CAP],
            head: 0,
            len: 0,
        }
    }

    fn free(&self) -> usize {
        RING_CAP - self.len
    }

    fn push(&mut self, data: &[u8]) -> usize {
        let n = data.len().min(self.free());
        for i in 0..n {
            let pos = (self.head + self.len + i) % RING_CAP;
            self.buf[pos] = data[i];
        }
        self.len += n;
        n
    }

    fn peek(&self, out: &mut [u8]) -> usize {
        let n = out.len().min(self.len);
        for i in 0..n {
            out[i] = self.buf[(self.head + i) % RING_CAP];
        }
        n
    }

    fn pop(&mut self, out: &mut [u8]) -> usize {
        let n = out.len().min(self.len);
        for i in 0..n {
            out[i] = self.buf[(self.head + i) % RING_CAP];
        }
        self.head = (self.head + n) % RING_CAP;
        self.len -= n;
        n
    }

    fn discard(&mut self, n: usize) {
        let n = n.min(self.len);
        self.head = (self.head + n) % RING_CAP;
        self.len -= n;
    }
}

// ---------------------------------------------------------------- Таблицы сокетов

const MAXSOCK: usize = 32;
const MAXPAIR: usize = 32;
const BACKLOG_MAX: usize = 8;
const SOCK_FD_BASE: i32 = 0x4000_0000;

#[derive(Clone, Copy)]
struct SocketSlot {
    used: bool,
    kind: i32,
    family: u16,
    protocol: i32,
    bound: bool,
    listening: bool,
    connected: bool,
    nonblock: bool,
    reuse: bool,
    shutdown_rd: bool,
    shutdown_wr: bool,
    local: Endpoint,
    remote: Endpoint,
    pair: i32,
    side: u8,
    accept_q: [i32; BACKLOG_MAX],
    accept_head: u8,
    accept_len: u8,
    dgram_rx: Ring,
}

const SOCKET_EMPTY: SocketSlot = SocketSlot {
    used: false,
    kind: 0,
    family: 0,
    protocol: 0,
    bound: false,
    listening: false,
    connected: false,
    nonblock: false,
    reuse: false,
    shutdown_rd: false,
    shutdown_wr: false,
    local: Endpoint::new(),
    remote: Endpoint::new(),
    pair: -1,
    side: 0,
    accept_q: [-1; BACKLOG_MAX],
    accept_head: 0,
    accept_len: 0,
    dgram_rx: Ring::new(),
};

#[derive(Clone, Copy)]
struct PairSlot {
    used: bool,
    open: [bool; 2],
    write_open: [bool; 2],
    c2s: Ring,
    s2c: Ring,
}

const PAIR_EMPTY: PairSlot = PairSlot {
    used: false,
    open: [false, false],
    write_open: [false, false],
    c2s: Ring::new(),
    s2c: Ring::new(),
};

static mut SOCKETS: [SocketSlot; MAXSOCK] = [SOCKET_EMPTY; MAXSOCK];
static mut PAIRS: [PairSlot; MAXPAIR] = [PAIR_EMPTY; MAXPAIR];
static LOCK: AtomicBool = AtomicBool::new(false);

struct Guard;

impl Guard {
    fn new() -> Self {
        while LOCK
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            core::hint::spin_loop();
        }
        Guard
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        LOCK.store(false, Ordering::Release);
    }
}

unsafe fn alloc_socket() -> Option<usize> {
    for i in 0..MAXSOCK {
        if !SOCKETS[i].used {
            SOCKETS[i] = SOCKET_EMPTY;
            SOCKETS[i].used = true;
            SOCKETS[i].pair = -1;
            return Some(i);
        }
    }
    None
}

unsafe fn alloc_pair() -> Option<usize> {
    for i in 0..MAXPAIR {
        if !PAIRS[i].used {
            PAIRS[i] = PAIR_EMPTY;
            PAIRS[i].used = true;
            PAIRS[i].open = [true, true];
            PAIRS[i].write_open = [true, true];
            return Some(i);
        }
    }
    None
}

fn fd_of(idx: usize) -> i32 {
    SOCK_FD_BASE + idx as i32
}

fn idx_of(fd: i32) -> Option<usize> {
    if fd < SOCK_FD_BASE {
        return None;
    }
    let idx = (fd - SOCK_FD_BASE) as usize;
    if idx < MAXSOCK {
        Some(idx)
    } else {
        None
    }
}

fn ephemeral_port(idx: usize) -> u16 {
    49152 + idx as u16
}

pub fn is_socket_fd(fd: i32) -> bool {
    if let Some(idx) = idx_of(fd) {
        let _g = Guard::new();
        unsafe { SOCKETS[idx].used }
    } else {
        false
    }
}

/// Возвращает флаг O_NONBLOCK сокета.
pub fn socket_is_nonblock(fd: i32) -> bool {
    if let Some(idx) = idx_of(fd) {
        let _g = Guard::new();
        unsafe { SOCKETS[idx].used && SOCKETS[idx].nonblock }
    } else {
        false
    }
}

/// Устанавливает/снимает флаг O_NONBLOCK сокета.
pub fn socket_set_nonblock(fd: i32, on: bool) {
    if let Some(idx) = idx_of(fd) {
        let _g = Guard::new();
        unsafe {
            if SOCKETS[idx].used {
                SOCKETS[idx].nonblock = on;
            }
        }
    }
}

fn kind_flags(ty: i32) -> i32 {
    ty & 0xf
}

fn default_protocol(family: u16, kind: i32) -> i32 {
    match (family, kind) {
        (AF_INET, SOCK_STREAM) | (AF_INET6, SOCK_STREAM) => IPPROTO_TCP,
        (AF_INET, SOCK_DGRAM) | (AF_INET6, SOCK_DGRAM) => IPPROTO_UDP,
        _ => 0,
    }
}

// ---------------------------------------------------------------- Сокеты: создание

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn socket(domain: i32, ty: i32, protocol: i32) -> i32 {
    let family = domain as u16;
    let kind = kind_flags(ty);
    if !matches!(family, AF_INET | AF_INET6 | AF_UNIX) {
        set_errno(EAFNOSUPPORT);
        return -1;
    }
    if !matches!(kind, SOCK_STREAM | SOCK_DGRAM) {
        if kind == SOCK_RAW {
            set_errno(EPROTONOSUPPORT);
        } else {
            set_errno(ESOCKTNOSUPPORT);
        }
        return -1;
    }
    if protocol != 0 && protocol != default_protocol(family, kind) {
        set_errno(EPROTONOSUPPORT);
        return -1;
    }
    let _g = Guard::new();
    unsafe {
        match alloc_socket() {
            Some(idx) => {
                SOCKETS[idx].kind = kind;
                SOCKETS[idx].family = family;
                SOCKETS[idx].protocol = if protocol == 0 {
                    default_protocol(family, kind)
                } else {
                    protocol
                };
                SOCKETS[idx].nonblock = ty & SOCK_NONBLOCK != 0;
                fd_of(idx)
            }
            None => {
                set_errno(EMFILE);
                -1
            }
        }
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn socketpair(
    domain: i32,
    ty: i32,
    protocol: i32,
    sv: *mut i32,
) -> i32 {
    if sv.is_null() {
        set_errno(EFAULT);
        return -1;
    }
    if !matches!(domain as u16, AF_INET | AF_INET6 | AF_UNIX) {
        set_errno(EAFNOSUPPORT);
        return -1;
    }
    let kind = kind_flags(ty);
    if !matches!(kind, SOCK_STREAM | SOCK_DGRAM) {
        set_errno(ESOCKTNOSUPPORT);
        return -1;
    }
    let _g = Guard::new();
    unsafe {
        let a = match alloc_socket() {
            Some(i) => i,
            None => {
                set_errno(EMFILE);
                return -1;
            }
        };
        let b = match alloc_socket() {
            Some(i) => i,
            None => {
                SOCKETS[a].used = false;
                set_errno(EMFILE);
                return -1;
            }
        };
        let p = match alloc_pair() {
            Some(i) => i,
            None => {
                SOCKETS[a].used = false;
                SOCKETS[b].used = false;
                set_errno(EMFILE);
                return -1;
            }
        };
        for (idx, side) in [(a, 0u8), (b, 1u8)] {
            SOCKETS[idx].kind = kind;
            SOCKETS[idx].family = domain as u16;
            SOCKETS[idx].protocol = protocol;
            SOCKETS[idx].connected = true;
            SOCKETS[idx].pair = p as i32;
            SOCKETS[idx].side = side;
            SOCKETS[idx].nonblock = ty & SOCK_NONBLOCK != 0;
        }
        *sv = fd_of(a);
        *sv.add(1) = fd_of(b);
        0
    }
}

// ---------------------------------------------------------------- bind/listen/accept/connect

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn bind(fd: i32, addr: *const u8, addrlen: u32) -> i32 {
    let idx = match idx_of(fd) {
        Some(i) => i,
        None => {
            set_errno(EBADF);
            return -1;
        }
    };
    if addr.is_null() {
        set_errno(EFAULT);
        return -1;
    }
    let (family, ep) = match parse_sockaddr(addr, addrlen) {
        Some(v) => v,
        None => return -1,
    };
    let _g = Guard::new();
    let s = &mut SOCKETS[idx];
    if !s.used {
        set_errno(EBADF);
        return -1;
    }
    if s.family != family {
        set_errno(EINVAL);
        return -1;
    }
    if s.bound {
        set_errno(EINVAL);
        return -1;
    }
    // Проверяем занятость адреса.
    for i in 0..MAXSOCK {
        if i == idx {
            continue;
        }
        let o = &SOCKETS[i];
        if !o.used || !o.bound || o.family != family {
            continue;
        }
        let same = match family {
            AF_UNIX => {
                o.local.path_len == ep.path_len
                    && o.local.path[..ep.path_len as usize] == ep.path[..ep.path_len as usize]
            }
            _ => {
                o.local.port == ep.port
                    && (addr_is_any(family, &o.local.addr) || addr_is_any(family, &ep.addr)
                        || addr_eq(family, &o.local.addr, &ep.addr))
            }
        };
        if same && !s.reuse {
            set_errno(EADDRINUSE);
            return -1;
        }
    }
    s.local = ep;
    s.local.port = if ep.port == 0 { ephemeral_port(idx) } else { ep.port };
    s.bound = true;
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn listen(fd: i32, _backlog: i32) -> i32 {
    let idx = match idx_of(fd) {
        Some(i) => i,
        None => {
            set_errno(EBADF);
            return -1;
        }
    };
    let _g = Guard::new();
    unsafe {
        let s = &mut SOCKETS[idx];
        if !s.used {
            set_errno(EBADF);
            return -1;
        }
        if s.kind != SOCK_STREAM {
            set_errno(EOPNOTSUPP);
            return -1;
        }
        if !s.bound {
            s.local = Endpoint::new();
            s.local.port = ephemeral_port(idx);
            s.bound = true;
        }
        s.listening = true;
        0
    }
}

fn pop_accept(s: &mut SocketSlot) -> Option<i32> {
    if s.accept_len == 0 {
        return None;
    }
    let v = s.accept_q[s.accept_head as usize];
    s.accept_head = (s.accept_head + 1) % BACKLOG_MAX as u8;
    s.accept_len -= 1;
    Some(v)
}

fn push_accept(s: &mut SocketSlot, idx: i32) -> bool {
    if s.accept_len as usize >= BACKLOG_MAX {
        return false;
    }
    let pos = (s.accept_head as usize + s.accept_len as usize) % BACKLOG_MAX;
    s.accept_q[pos] = idx;
    s.accept_len += 1;
    true
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn accept(fd: i32, addr: *mut u8, addrlen: *mut u32) -> i32 {
    accept4(fd, addr, addrlen, 0)
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn accept4(
    fd: i32,
    addr: *mut u8,
    addrlen: *mut u32,
    flags: i32,
) -> i32 {
    let idx = match idx_of(fd) {
        Some(i) => i,
        None => {
            set_errno(EBADF);
            return -1;
        }
    };
    loop {
        let (new_idx, nonblock, family, remote);
        {
            let _g = Guard::new();
            let s = &mut SOCKETS[idx];
            if !s.used {
                set_errno(EBADF);
                return -1;
            }
            if s.kind != SOCK_STREAM || !s.listening {
                set_errno(EINVAL);
                return -1;
            }
            if let Some(n) = pop_accept(s) {
                new_idx = n as usize;
                nonblock = s.nonblock;
                family = s.family;
                remote = SOCKETS[new_idx].remote;
            } else {
                if s.nonblock {
                    set_errno(EAGAIN);
                    return -1;
                }
                drop(_g);
                sleep_ms(1);
                continue;
            }
        }
        let _g = Guard::new();
        SOCKETS[new_idx].nonblock = nonblock || flags & SOCK_NONBLOCK != 0;
        if write_sockaddr(addr, addrlen, family, &remote) != 0 {
            return -1;
        }
        return fd_of(new_idx);
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn connect(fd: i32, addr: *const u8, addrlen: u32) -> i32 {
    let idx = match idx_of(fd) {
        Some(i) => i,
        None => {
            set_errno(EBADF);
            return -1;
        }
    };
    if addr.is_null() {
        set_errno(EFAULT);
        return -1;
    }
    let (family, ep) = match parse_sockaddr(addr, addrlen) {
        Some(v) => v,
        None => return -1,
    };
    let _g = Guard::new();
    let s = &mut SOCKETS[idx];
    if !s.used {
        set_errno(EBADF);
        return -1;
    }
    if s.family != family {
        set_errno(EAFNOSUPPORT);
        return -1;
    }
    if s.connected {
        set_errno(EISCONN);
        return -1;
    }
    if s.kind == SOCK_DGRAM {
        s.remote = ep;
        s.connected = true;
        return 0;
    }
    // AF_INET/AF_INET6: внешние адреса требуют реального стека/драйвера.
    if family != AF_UNIX {
        let loopback = if family == AF_INET {
            is_loopback_v4(&ep.addr)
        } else {
            is_loopback_v6(&ep.addr)
        };
        if !loopback {
            set_errno(ENETUNREACH);
            return -1;
        }
    }
    // Ищем слушающий сокет.
    let mut listener: Option<usize> = None;
    for i in 0..MAXSOCK {
        if i == idx {
            continue;
        }
        let o = &SOCKETS[i];
        if !o.used || !o.listening || o.kind != SOCK_STREAM || o.family != family {
            continue;
        }
        let matches = if family == AF_UNIX {
            o.local.path_len == ep.path_len
                && o.local.path[..ep.path_len as usize] == ep.path[..ep.path_len as usize]
        } else {
            o.local.port == ep.port
                && (addr_is_any(family, &o.local.addr)
                    || addr_eq(family, &o.local.addr, &ep.addr))
        };
        if matches {
            listener = Some(i);
            break;
        }
    }
    let lidx = match listener {
        Some(i) => i,
        None => {
            set_errno(ECONNREFUSED);
            return -1;
        }
    };
    let pidx = match alloc_pair() {
        Some(p) => p,
        None => {
            set_errno(ENOBUFS);
            return -1;
        }
    };
    let sidx = match alloc_socket() {
        Some(si) => si,
        None => {
            PAIRS[pidx].used = false;
            set_errno(ENOBUFS);
            return -1;
        }
    };
    // Клиентская сторона.
    if !s.bound {
        s.local = Endpoint::new();
        s.local.port = ephemeral_port(idx);
        s.bound = true;
    }
    s.remote = ep;
    s.connected = true;
    s.pair = pidx as i32;
    s.side = 0;
    // Серверная сторона.
    let server = &mut SOCKETS[sidx];
    server.kind = SOCK_STREAM;
    server.family = family;
    server.protocol = IPPROTO_TCP;
    server.connected = true;
    server.pair = pidx as i32;
    server.side = 1;
    server.local = SOCKETS[lidx].local;
    server.remote = SOCKETS[idx].local;
    server.bound = true;
    if !push_accept(&mut SOCKETS[lidx], sidx as i32) {
        PAIRS[pidx].used = false;
        SOCKETS[sidx].used = false;
        SOCKETS[idx].connected = false;
        SOCKETS[idx].pair = -1;
        set_errno(ECONNREFUSED);
        return -1;
    }
    0
}

// ---------------------------------------------------------------- Чтение/запись потока

fn stream_ring<'a>(p: &'a mut PairSlot, side: u8, write: bool) -> &'a mut Ring {
    if write {
        if side == 0 {
            &mut p.c2s
        } else {
            &mut p.s2c
        }
    } else if side == 0 {
        &mut p.s2c
    } else {
        &mut p.c2s
    }
}

unsafe fn stream_send(idx: usize, buf: *const u8, len: usize, flags: i32) -> isize {
    if len == 0 {
        return 0;
    }
    let src = core::slice::from_raw_parts(buf, len);
    loop {
        let _g = Guard::new();
        let s = &SOCKETS[idx];
        if !s.used {
            set_errno(EBADF);
            return -1;
        }
        if !s.connected {
            set_errno(ENOTCONN);
            return -1;
        }
        if s.shutdown_wr {
            set_errno(EPIPE);
            return -1;
        }
        if s.pair < 0 {
            set_errno(ENOTCONN);
            return -1;
        }
        let p = &mut PAIRS[s.pair as usize];
        if !p.used {
            set_errno(EPIPE);
            return -1;
        }
        let peer = (s.side ^ 1) as usize;
        if !p.open[peer] {
            set_errno(EPIPE);
            return -1;
        }
        let nonblock = s.nonblock;
        let ring = stream_ring(p, s.side, true);
        if ring.free() == 0 {
            if nonblock {
                set_errno(EAGAIN);
                return -1;
            }
            drop(_g);
            sleep_ms(1);
            continue;
        }
        let n = ring.push(src);
        return n as isize;
    }
}

unsafe fn stream_recv(idx: usize, buf: *mut u8, len: usize, flags: i32) -> isize {
    if len == 0 {
        return 0;
    }
    let out = core::slice::from_raw_parts_mut(buf, len);
    loop {
        let _g = Guard::new();
        let s = &SOCKETS[idx];
        if !s.used {
            set_errno(EBADF);
            return -1;
        }
        if !s.connected || s.pair < 0 {
            set_errno(ENOTCONN);
            return -1;
        }
        if s.shutdown_rd {
            return 0;
        }
        let p = &mut PAIRS[s.pair as usize];
        if !p.used {
            return 0;
        }
        let peer = (s.side ^ 1) as usize;
        let nonblock = s.nonblock;
        let ring = stream_ring(p, s.side, false);
        if ring.len > 0 {
            let n = if flags & MSG_PEEK != 0 {
                ring.peek(out)
            } else {
                ring.pop(out)
            };
            return n as isize;
        }
        // Буфер пуст: если пишущая сторона закрыта — конец файла.
        if !p.write_open[peer] || !p.open[peer] {
            return 0;
        }
        if nonblock {
            set_errno(EAGAIN);
            return -1;
        }
        drop(_g);
        sleep_ms(1);
    }
}

// ---------------------------------------------------------------- UDP datagram

fn dg_push(rx: &mut Ring, family: u16, src: &Endpoint, data: &[u8]) -> bool {
    let n = data.len().min(RING_CAP - DG_HDR);
    if rx.free() < DG_HDR + n {
        return false;
    }
    let mut hdr = [0u8; DG_HDR];
    hdr[0..2].copy_from_slice(&(n as u16).to_ne_bytes());
    hdr[2..4].copy_from_slice(&family.to_ne_bytes());
    hdr[4..6].copy_from_slice(&src.port.to_be_bytes());
    hdr[8..24].copy_from_slice(&src.addr);
    rx.push(&hdr);
    rx.push(&data[..n]);
    true
}

unsafe fn dg_pop(rx: &mut Ring, buf: *mut u8, len: usize, src: *mut u8, srclen: *mut u32) -> isize {
    if rx.len < DG_HDR {
        set_errno(EAGAIN);
        return -1;
    }
    let mut hdr = [0u8; DG_HDR];
    rx.peek(&mut hdr);
    let n = u16::from_ne_bytes([hdr[0], hdr[1]]) as usize;
    if rx.len < DG_HDR + n {
        rx.len = 0;
        set_errno(EIO);
        return -1;
    }
    rx.discard(DG_HDR);
    let copy = if buf.is_null() { 0 } else { len.min(n) };
    if copy > 0 {
        let out = core::slice::from_raw_parts_mut(buf, copy);
        rx.pop(out);
    }
    rx.discard(n - copy);
    if !src.is_null() {
        let family = u16::from_ne_bytes([hdr[2], hdr[3]]);
        let mut ep = Endpoint::new();
        ep.port = u16::from_be(u16::from_ne_bytes([hdr[4], hdr[5]]));
        memcpy(ep.addr.as_mut_ptr(), hdr[8..24].as_ptr(), 16);
        let _ = write_sockaddr(src, srclen, family, &ep);
    }
    n as isize
}

unsafe fn dgram_sendto(
    idx: usize,
    buf: *const u8,
    len: usize,
    addr: *const u8,
    addrlen: u32,
) -> isize {
    let data = core::slice::from_raw_parts(buf, len);
    let _g = Guard::new();
    let s = &SOCKETS[idx];
    if !s.used {
        set_errno(EBADF);
        return -1;
    }
    let (family, dest) = if !addr.is_null() {
        match parse_sockaddr(addr, addrlen) {
            Some(v) => v,
            None => return -1,
        }
    } else if s.connected {
        (s.family, s.remote)
    } else {
        set_errno(EDESTADDRREQ);
        return -1;
    };
    if family != s.family {
        set_errno(EAFNOSUPPORT);
        return -1;
    }
    if family != AF_UNIX {
        let loopback = if family == AF_INET {
            is_loopback_v4(&dest.addr)
        } else {
            is_loopback_v6(&dest.addr)
        };
        if !loopback {
            set_errno(ENETUNREACH);
            return -1;
        }
    }
    // Автоматически назначаем локальный эфемерный порт.
    let s = &mut SOCKETS[idx];
    if !s.bound {
        s.local = Endpoint::new();
        s.local.port = ephemeral_port(idx);
        s.bound = true;
    }
    let src = s.local;
    // Ищем получателя.
    for i in 0..MAXSOCK {
        if i == idx {
            continue;
        }
        let o = &SOCKETS[i];
        if !o.used || !o.bound || o.kind != SOCK_DGRAM || o.family != family {
            continue;
        }
        let matches = if family == AF_UNIX {
            o.local.path_len == dest.path_len
                && o.local.path[..dest.path_len as usize] == dest.path[..dest.path_len as usize]
        } else {
            o.local.port == dest.port
                && (addr_is_any(family, &o.local.addr)
                    || addr_eq(family, &o.local.addr, &dest.addr))
        };
        if matches {
            dg_push(&mut SOCKETS[i].dgram_rx, family, &src, data);
            return len as isize;
        }
    }
    // Для loopback без получателя датаграмма просто теряется (как в UDP).
    len as isize
}

// ---------------------------------------------------------------- Публичный API сокетов

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn send(fd: i32, buf: *const u8, len: usize, flags: i32) -> isize {
    let idx = match idx_of(fd) {
        Some(i) => i,
        None => {
            set_errno(EBADF);
            return -1;
        }
    };
    if buf.is_null() && len != 0 {
        set_errno(EFAULT);
        return -1;
    }
    {
        let _g = Guard::new();
        if !SOCKETS[idx].used {
            set_errno(EBADF);
            return -1;
        }
        if !SOCKETS[idx].connected {
            set_errno(ENOTCONN);
            return -1;
        }
        if SOCKETS[idx].kind == SOCK_DGRAM {
            let remote = SOCKETS[idx].remote;
            drop(_g);
            let mut sa = [0u8; 32];
            let mut sl = 32u32;
            let family = SOCKETS[idx].family;
            write_sockaddr(sa.as_mut_ptr(), &mut sl, family, &remote);
            return dgram_sendto(idx, buf, len, sa.as_ptr(), sl);
        }
    }
    stream_send(idx, buf, len, flags)
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn recv(fd: i32, buf: *mut u8, len: usize, flags: i32) -> isize {
    let idx = match idx_of(fd) {
        Some(i) => i,
        None => {
            set_errno(EBADF);
            return -1;
        }
    };
    if buf.is_null() && len != 0 {
        set_errno(EFAULT);
        return -1;
    }
    let is_dgram;
    {
        let _g = Guard::new();
        if !SOCKETS[idx].used {
            set_errno(EBADF);
            return -1;
        }
        if !SOCKETS[idx].connected {
            set_errno(ENOTCONN);
            return -1;
        }
        is_dgram = SOCKETS[idx].kind == SOCK_DGRAM;
    }
    if is_dgram {
        loop {
            let _g = Guard::new();
            let s = &mut SOCKETS[idx];
            if s.dgram_rx.len >= DG_HDR {
                return dg_pop(&mut s.dgram_rx, buf, len, core::ptr::null_mut(), core::ptr::null_mut());
            }
            if s.nonblock {
                set_errno(EAGAIN);
                return -1;
            }
            drop(_g);
            sleep_ms(1);
        }
    }
    stream_recv(idx, buf, len, flags)
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sendto(
    fd: i32,
    buf: *const u8,
    len: usize,
    flags: i32,
    dest: *const u8,
    destlen: u32,
) -> isize {
    let idx = match idx_of(fd) {
        Some(i) => i,
        None => {
            set_errno(EBADF);
            return -1;
        }
    };
    if buf.is_null() && len != 0 {
        set_errno(EFAULT);
        return -1;
    }
    let kind;
    {
        let _g = Guard::new();
        if !SOCKETS[idx].used {
            set_errno(EBADF);
            return -1;
        }
        kind = SOCKETS[idx].kind;
    }
    if kind == SOCK_DGRAM {
        return dgram_sendto(idx, buf, len, dest, destlen);
    }
    if !dest.is_null() {
        let _g = Guard::new();
        if SOCKETS[idx].connected {
            set_errno(EISCONN);
            return -1;
        }
    }
    stream_send(idx, buf, len, flags)
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn recvfrom(
    fd: i32,
    buf: *mut u8,
    len: usize,
    flags: i32,
    src: *mut u8,
    srclen: *mut u32,
) -> isize {
    let idx = match idx_of(fd) {
        Some(i) => i,
        None => {
            set_errno(EBADF);
            return -1;
        }
    };
    if buf.is_null() && len != 0 {
        set_errno(EFAULT);
        return -1;
    }
    let is_dgram;
    {
        let _g = Guard::new();
        if !SOCKETS[idx].used {
            set_errno(EBADF);
            return -1;
        }
        is_dgram = SOCKETS[idx].kind == SOCK_DGRAM;
    }
    if is_dgram {
        loop {
            let _g = Guard::new();
            let s = &mut SOCKETS[idx];
            if s.dgram_rx.len >= DG_HDR {
                return dg_pop(&mut s.dgram_rx, buf, len, src, srclen);
            }
            if s.nonblock {
                set_errno(EAGAIN);
                return -1;
            }
            drop(_g);
            sleep_ms(1);
        }
    }
    // Для потока возвращаем адрес пира, если он запрошен.
    if !src.is_null() {
        let _g = Guard::new();
        let family = SOCKETS[idx].family;
        let remote = SOCKETS[idx].remote;
        let _ = write_sockaddr(src, srclen, family, &remote);
    }
    stream_recv(idx, buf, len, flags)
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sendmsg(fd: i32, msg: *const MsgHdr, flags: i32) -> isize {
    if msg.is_null() {
        set_errno(EFAULT);
        return -1;
    }
    let m = &*msg;
    let total: usize = if m.msg_iov.is_null() {
        0
    } else {
        let mut t = 0usize;
        for i in 0..m.msg_iovlen {
            t += (*m.msg_iov.add(i)).iov_len;
        }
        t
    };
    if total == 0 {
        return 0;
    }
    let tmp = malloc(total);
    if tmp.is_null() {
        set_errno(ENOMEM);
        return -1;
    }
    let mut off = 0usize;
    for i in 0..m.msg_iovlen {
        let v = &*m.msg_iov.add(i);
        if v.iov_len > 0 {
            memcpy(tmp.add(off), v.iov_base, v.iov_len);
            off += v.iov_len;
        }
    }
    let ret = sendto(fd, tmp, total, flags, m.msg_name, m.msg_namelen);
    free(tmp);
    ret
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn recvmsg(fd: i32, msg: *mut MsgHdr, flags: i32) -> isize {
    if msg.is_null() {
        set_errno(EFAULT);
        return -1;
    }
    let m = &mut *msg;
    let total: usize = if m.msg_iov.is_null() {
        0
    } else {
        let mut t = 0usize;
        for i in 0..m.msg_iovlen {
            t += (*m.msg_iov.add(i)).iov_len;
        }
        t
    };
    if total == 0 {
        return 0;
    }
    let tmp = malloc(total);
    if tmp.is_null() {
        set_errno(ENOMEM);
        return -1;
    }
    let ret = recvfrom(fd, tmp, total, flags, m.msg_name, &mut m.msg_namelen);
    if ret > 0 {
        let mut off = 0usize;
        let n = ret as usize;
        for i in 0..m.msg_iovlen {
            if off >= n {
                break;
            }
            let v = &mut *m.msg_iov.add(i);
            let take = v.iov_len.min(n - off);
            if take > 0 {
                memcpy(v.iov_base, tmp.add(off), take);
                off += take;
            }
        }
        m.msg_flags = 0;
    }
    free(tmp);
    ret
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn shutdown(fd: i32, how: i32) -> i32 {
    let idx = match idx_of(fd) {
        Some(i) => i,
        None => {
            set_errno(EBADF);
            return -1;
        }
    };
    let _g = Guard::new();
    let s = &mut SOCKETS[idx];
    if !s.used {
        set_errno(EBADF);
        return -1;
    }
    if !s.connected {
        set_errno(ENOTCONN);
        return -1;
    }
    match how {
        SHUT_RD => s.shutdown_rd = true,
        SHUT_WR => {
            s.shutdown_wr = true;
            if s.pair >= 0 {
                let p = &mut PAIRS[s.pair as usize];
                if p.used {
                    p.write_open[s.side as usize] = false;
                }
            }
        }
        SHUT_RDWR => {
            s.shutdown_rd = true;
            s.shutdown_wr = true;
            if s.pair >= 0 {
                let p = &mut PAIRS[s.pair as usize];
                if p.used {
                    p.write_open[s.side as usize] = false;
                }
            }
        }
        _ => {
            set_errno(EINVAL);
            return -1;
        }
    }
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn getsockname(fd: i32, addr: *mut u8, addrlen: *mut u32) -> i32 {
    let idx = match idx_of(fd) {
        Some(i) => i,
        None => {
            set_errno(EBADF);
            return -1;
        }
    };
    let _g = Guard::new();
    let s = &SOCKETS[idx];
    if !s.used {
        set_errno(EBADF);
        return -1;
    }
    write_sockaddr(addr, addrlen, s.family, &s.local)
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn getpeername(fd: i32, addr: *mut u8, addrlen: *mut u32) -> i32 {
    let idx = match idx_of(fd) {
        Some(i) => i,
        None => {
            set_errno(EBADF);
            return -1;
        }
    };
    let _g = Guard::new();
    let s = &SOCKETS[idx];
    if !s.used {
        set_errno(EBADF);
        return -1;
    }
    if !s.connected {
        set_errno(ENOTCONN);
        return -1;
    }
    write_sockaddr(addr, addrlen, s.family, &s.remote)
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn getsockopt(
    fd: i32,
    level: i32,
    optname: i32,
    optval: *mut u8,
    optlen: *mut u32,
) -> i32 {
    let idx = match idx_of(fd) {
        Some(i) => i,
        None => {
            set_errno(EBADF);
            return -1;
        }
    };
    let _g = Guard::new();
    let s = &SOCKETS[idx];
    if !s.used {
        set_errno(EBADF);
        return -1;
    }
    if level != SOL_SOCKET {
        set_errno(ENOPROTOOPT);
        return -1;
    }
    if optval.is_null() || optlen.is_null() || *optlen < 4 {
        set_errno(EINVAL);
        return -1;
    }
    let v: i32 = match optname {
        SO_TYPE => s.kind,
        SO_ERROR => 0,
        SO_SNDBUF | SO_RCVBUF => RING_CAP as i32,
        SO_REUSEADDR => s.reuse as i32,
        _ => {
            set_errno(ENOPROTOOPT);
            return -1;
        }
    };
    core::ptr::write_unaligned(optval as *mut i32, v);
    *optlen = 4;
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn setsockopt(
    fd: i32,
    level: i32,
    optname: i32,
    optval: *const u8,
    optlen: u32,
) -> i32 {
    let idx = match idx_of(fd) {
        Some(i) => i,
        None => {
            set_errno(EBADF);
            return -1;
        }
    };
    let _g = Guard::new();
    let s = &mut SOCKETS[idx];
    if !s.used {
        set_errno(EBADF);
        return -1;
    }
    if level != SOL_SOCKET {
        set_errno(ENOPROTOOPT);
        return -1;
    }
    match optname {
        SO_REUSEADDR => {
            if optval.is_null() || optlen < 4 {
                set_errno(EINVAL);
                return -1;
            }
            s.reuse = core::ptr::read_unaligned(optval as *const i32) != 0;
            0
        }
        SO_SNDBUF | SO_RCVBUF | SO_RCVTIMEO | SO_SNDTIMEO | SO_LINGER => 0,
        _ => {
            set_errno(ENOPROTOOPT);
            -1
        }
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn sockatmark(_fd: i32) -> i32 {
    0
}

// ---------------------------------------------------------------- Хуки read/write/close

pub unsafe fn socket_read(fd: i32, buf: *mut u8, len: usize) -> isize {
    if let Some(idx) = idx_of(fd) {
        let kind;
        {
            let _g = Guard::new();
            if !SOCKETS[idx].used {
                set_errno(EBADF);
                return -1;
            }
            kind = SOCKETS[idx].kind;
        }
        if kind == SOCK_DGRAM {
            recv(fd, buf, len, 0)
        } else {
            stream_recv(idx, buf, len, 0)
        }
    } else {
        set_errno(EBADF);
        -1
    }
}

pub unsafe fn socket_write(fd: i32, buf: *const u8, len: usize) -> isize {
    if let Some(idx) = idx_of(fd) {
        let kind;
        {
            let _g = Guard::new();
            if !SOCKETS[idx].used {
                set_errno(EBADF);
                return -1;
            }
            kind = SOCKETS[idx].kind;
        }
        if kind == SOCK_DGRAM {
            send(fd, buf, len, 0)
        } else {
            stream_send(idx, buf, len, 0)
        }
    } else {
        set_errno(EBADF);
        -1
    }
}

pub fn socket_close(fd: i32) -> i32 {
    let idx = match idx_of(fd) {
        Some(i) => i,
        None => {
            set_errno(EBADF);
            return -1;
        }
    };
    let _g = Guard::new();
    unsafe {
        let s = &mut SOCKETS[idx];
        if !s.used {
            set_errno(EBADF);
            return -1;
        }
        if s.pair >= 0 {
            let p = &mut PAIRS[s.pair as usize];
            if p.used {
                p.open[s.side as usize] = false;
                p.write_open[s.side as usize] = false;
                if !p.open[0] && !p.open[1] {
                    p.used = false;
                }
            }
        }
        s.used = false;
        0
    }
}

// ---------------------------------------------------------------- select/poll

const POLLIN: i16 = 0x001;
const POLLOUT: i16 = 0x004;
const POLLERR: i16 = 0x008;
const POLLHUP: i16 = 0x010;
const POLLNVAL: i16 = 0x020;

unsafe fn socket_readable(idx: usize) -> bool {
    let s = &SOCKETS[idx];
    if !s.used {
        return false;
    }
    if s.listening {
        return s.accept_len > 0;
    }
    if s.kind == SOCK_DGRAM {
        return s.dgram_rx.len >= DG_HDR;
    }
    if !s.connected || s.pair < 0 {
        return false;
    }
    let p = &PAIRS[s.pair as usize];
    if !p.used {
        return true;
    }
    let peer = (s.side ^ 1) as usize;
    let ring = if s.side == 0 { &p.s2c } else { &p.c2s };
    ring.len > 0 || !p.write_open[peer] || !p.open[peer]
}

unsafe fn socket_writable(idx: usize) -> bool {
    let s = &SOCKETS[idx];
    if !s.used {
        return false;
    }
    if s.kind == SOCK_DGRAM {
        return true;
    }
    if !s.connected || s.pair < 0 {
        return false;
    }
    let p = &PAIRS[s.pair as usize];
    if !p.used {
        return false;
    }
    let ring = if s.side == 0 { &p.c2s } else { &p.s2c };
    ring.free() > 0 && p.open[(s.side ^ 1) as usize]
}

fn fd_set_test(set: *const u64, fd: i32) -> bool {
    if set.is_null() || fd < 0 {
        return false;
    }
    let word = (fd / 64) as usize;
    let bit = (fd % 64) as u32;
    unsafe { (*set.add(word) & (1u64 << bit)) != 0 }
}

unsafe fn fd_set_clear(set: *mut u64, fd: i32) {
    if set.is_null() || fd < 0 {
        return;
    }
    let word = (fd / 64) as usize;
    let bit = (fd % 64) as u32;
    *set.add(word) &= !(1u64 << bit);
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn select(
    nfds: i32,
    readfds: *mut u64,
    writefds: *mut u64,
    exceptfds: *mut u64,
    timeout: *mut TimeVal,
) -> i32 {
    loop {
        let _g = Guard::new();
        let mut ready = 0;
        for fd in 0..nfds.max(0) {
            if fd_set_test(readfds, fd) {
                let is_ready = if let Some(idx) = idx_of(fd) {
                    socket_readable(idx)
                } else {
                    fd == 0
                };
                if is_ready {
                    ready += 1;
                } else {
                    fd_set_clear(readfds, fd);
                }
            }
            if fd_set_test(writefds, fd) {
                let is_ready = if let Some(idx) = idx_of(fd) {
                    socket_writable(idx)
                } else {
                    fd >= 1 && fd <= 2
                };
                if is_ready {
                    ready += 1;
                } else {
                    fd_set_clear(writefds, fd);
                }
            }
            if fd_set_test(exceptfds, fd) {
                fd_set_clear(exceptfds, fd);
            }
        }
        if ready > 0 {
            return ready;
        }
        if !timeout.is_null() {
            let tv = *timeout;
            drop(_g);
            if tv.tv_sec > 0 || tv.tv_usec > 0 {
                sleep_ms((tv.tv_sec as u64) * 1000 + (tv.tv_usec as u64) / 1000);
            }
            return 0;
        }
        drop(_g);
        sleep_ms(1);
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pselect(
    nfds: i32,
    readfds: *mut u64,
    writefds: *mut u64,
    exceptfds: *mut u64,
    timeout: *const TimeSpec,
    _sigmask: *const u64,
) -> i32 {
    if timeout.is_null() {
        return select(nfds, readfds, writefds, exceptfds, core::ptr::null_mut());
    }
    let mut tv = TimeVal {
        tv_sec: (*timeout).tv_sec,
        tv_usec: (*timeout).tv_nsec / 1000,
    };
    select(nfds, readfds, writefds, exceptfds, &mut tv)
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn poll(fds: *mut PollFd, nfds: usize, timeout: i32) -> i32 {
    if fds.is_null() && nfds != 0 {
        set_errno(EFAULT);
        return -1;
    }
    loop {
        let _g = Guard::new();
        let mut ready = 0;
        for i in 0..nfds {
            let p = &mut *fds.add(i);
            let mut rev = 0i16;
            if let Some(idx) = idx_of(p.fd) {
                if !SOCKETS[idx].used {
                    rev |= POLLNVAL;
                } else {
                    if p.events & POLLIN != 0 && socket_readable(idx) {
                        rev |= POLLIN;
                    }
                    if p.events & POLLOUT != 0 && socket_writable(idx) {
                        rev |= POLLOUT;
                    }
                }
            } else if p.fd == 0 {
                if p.events & POLLIN != 0 {
                    rev |= POLLIN;
                }
            } else if p.fd == 1 || p.fd == 2 {
                if p.events & POLLOUT != 0 {
                    rev |= POLLOUT;
                }
            } else {
                rev |= POLLNVAL;
            }
            p.revents = rev;
            if rev != 0 {
                ready += 1;
            }
        }
        if ready > 0 {
            return ready;
        }
        if timeout == 0 {
            return 0;
        }
        drop(_g);
        sleep_ms(if timeout > 0 { timeout as u64 } else { 1 });
        if timeout > 0 {
            return 0;
        }
    }
}

// ---------------------------------------------------------------- netdb

struct Service {
    name: &'static [u8],
    port: u16,
    proto: &'static [u8],
}

const SERVICES: &[Service] = &[
    Service { name: b"ftp", port: 21, proto: b"tcp" },
    Service { name: b"ssh", port: 22, proto: b"tcp" },
    Service { name: b"telnet", port: 23, proto: b"tcp" },
    Service { name: b"smtp", port: 25, proto: b"tcp" },
    Service { name: b"domain", port: 53, proto: b"udp" },
    Service { name: b"dns", port: 53, proto: b"udp" },
    Service { name: b"http", port: 80, proto: b"tcp" },
    Service { name: b"www", port: 80, proto: b"tcp" },
    Service { name: b"pop3", port: 110, proto: b"tcp" },
    Service { name: b"ntp", port: 123, proto: b"udp" },
    Service { name: b"imap", port: 143, proto: b"tcp" },
    Service { name: b"https", port: 443, proto: b"tcp" },
];

fn parse_service(s: &[u8], proto: &[u8]) -> Option<u16> {
    if !s.is_empty() && s.iter().all(|c| c.is_ascii_digit()) {
        let mut v: u32 = 0;
        for c in s {
            v = v * 10 + (c - b'0') as u32;
            if v > 65535 {
                return None;
            }
        }
        return Some(v as u16);
    }
    for svc in SERVICES {
        if svc.name == s && (proto.is_empty() || svc.proto == proto) {
            return Some(svc.port);
        }
    }
    None
}

fn protocol_for(family: u16, kind: i32) -> i32 {
    match (family, kind) {
        (AF_INET, SOCK_STREAM) | (AF_INET6, SOCK_STREAM) => IPPROTO_TCP,
        (AF_INET, SOCK_DGRAM) | (AF_INET6, SOCK_DGRAM) => IPPROTO_UDP,
        _ => 0,
    }
}

unsafe fn parse_node(node: *const u8, family: u16) -> Option<[u8; 16]> {
    let text = c_bytes(node);
    let mut out = [0u8; 16];
    match family {
        AF_INET => {
            let v = parse_ipv4(text)?;
            out[..4].copy_from_slice(&v);
            Some(out)
        }
        AF_INET6 => {
            let v = parse_ipv6(text)?;
            out.copy_from_slice(&v);
            Some(out)
        }
        _ => None,
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn getaddrinfo(
    node: *const u8,
    service: *const u8,
    hints: *const AddrInfo,
    res: *mut *mut AddrInfo,
) -> i32 {
    if res.is_null() {
        return EAI_FAIL;
    }
    *res = core::ptr::null_mut();

    let mut family = AF_UNSPEC;
    let mut socktype = 0i32;
    let mut protocol = 0i32;
    let mut flags = 0i32;
    if !hints.is_null() {
        family = (*hints).ai_family as u16;
        socktype = (*hints).ai_socktype;
        protocol = (*hints).ai_protocol;
        flags = (*hints).ai_flags;
    }
    let passive = flags & AI_PASSIVE != 0;
    let numeric = flags & AI_NUMERICHOST != 0;

    if family == AF_UNSPEC {
        if !node.is_null() {
            family = if c_bytes(node).contains(&b':') {
                AF_INET6
            } else {
                AF_INET
            };
        } else {
            family = AF_INET;
        }
    }
    if family != AF_INET && family != AF_INET6 {
        return EAI_FAMILY;
    }
    if socktype != 0 && socktype != SOCK_STREAM && socktype != SOCK_DGRAM {
        return EAI_SOCKTYPE;
    }
    if socktype == 0 {
        socktype = SOCK_STREAM;
    }
    if protocol == 0 {
        protocol = protocol_for(family, socktype);
    }

    let mut addr = [0u8; 16];
    let has_node = !node.is_null();
    if has_node {
        match parse_node(node, family) {
            Some(a) => addr = a,
            None => {
                if numeric {
                    return EAI_NONAME;
                }
                // DNS пока не поддерживается: имя разрешить нечем.
                return EAI_NONAME;
            }
        }
    } else if passive {
        addr = [0u8; 16];
    } else if family == AF_INET6 {
        addr[15] = 1;
    } else {
        addr[0] = 127;
        addr[3] = 1;
    }

    let port = if service.is_null() {
        0u16
    } else {
        let proto = if socktype == SOCK_DGRAM { &b"udp"[..] } else { &b"tcp"[..] };
        match parse_service(c_bytes(service), proto) {
            Some(p) => p,
            None => {
                if flags & AI_NUMERICSERV != 0 || !c_bytes(service).iter().all(|c| c.is_ascii_digit()) {
                    return EAI_SERVICE;
                }
                return EAI_SERVICE;
            }
        }
    };

    let info = calloc(1, core::mem::size_of::<AddrInfo>()) as *mut AddrInfo;
    if info.is_null() {
        return EAI_MEMORY;
    }
    let salen: u32 = if family == AF_INET { 16 } else { 28 };
    let sa = calloc(1, salen as usize);
    if sa.is_null() {
        free(info as *mut u8);
        return EAI_MEMORY;
    }
    let mut ep = Endpoint::new();
    ep.port = port;
    ep.addr = addr;
    let mut cap = salen;
    if write_sockaddr(sa, &mut cap, family, &ep) != 0 {
        free(sa);
        free(info as *mut u8);
        return EAI_FAIL;
    }
    (*info).ai_flags = flags;
    (*info).ai_family = family as i32;
    (*info).ai_socktype = socktype;
    (*info).ai_protocol = protocol;
    (*info).ai_addrlen = salen;
    (*info).ai_addr = sa;
    (*info).ai_next = core::ptr::null_mut();

    if flags & AI_CANONNAME != 0 {
        let text: &[u8] = if has_node { c_bytes(node) } else { b"localhost" };
        let canon = malloc(text.len() + 1);
        if !canon.is_null() {
            memcpy(canon, text.as_ptr(), text.len());
            *canon.add(text.len()) = 0;
            (*info).ai_canonname = canon;
        }
    }

    *res = info;
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn freeaddrinfo(res: *mut AddrInfo) {
    let mut p = res;
    while !p.is_null() {
        let next = (*p).ai_next;
        if !(*p).ai_addr.is_null() {
            free((*p).ai_addr);
        }
        if !(*p).ai_canonname.is_null() {
            free((*p).ai_canonname);
        }
        free(p as *mut u8);
        p = next;
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn getnameinfo(
    addr: *const u8,
    addrlen: u32,
    host: *mut u8,
    hostlen: u32,
    serv: *mut u8,
    servlen: u32,
    flags: i32,
) -> i32 {
    let (family, ep) = match parse_sockaddr(addr, addrlen) {
        Some(v) => v,
        None => return EAI_FAMILY,
    };
    if family == AF_UNIX {
        return EAI_FAMILY;
    }
    if !host.is_null() && hostlen > 0 {
        let mut tmp = [0u8; 64];
        let n = if family == AF_INET {
            format_ipv4(&ep.addr[..4].try_into().unwrap(), &mut tmp)
        } else {
            format_ipv6(&ep.addr, &mut tmp)
        };
        if (hostlen as usize) <= n {
            return EAI_OVERFLOW;
        }
        // Без DNS возвращаем числовой адрес; NI_NAMEREQD без имени — ошибка.
        if flags & NI_NAMEREQD != 0 && flags & NI_NUMERICHOST == 0 {
            return EAI_NONAME;
        }
        memcpy(host, tmp.as_ptr(), n);
        *host.add(n) = 0;
    }
    if !serv.is_null() && servlen > 0 {
        let mut tmp = [0u8; 16];
        let mut n = 0usize;
        let mut v = ep.port;
        let mut digits = [0u8; 5];
        let mut dn = 0usize;
        if v == 0 {
            digits[0] = b'0';
            dn = 1;
        }
        while v > 0 {
            digits[dn] = b'0' + (v % 10) as u8;
            dn += 1;
            v /= 10;
        }
        for i in (0..dn).rev() {
            tmp[n] = digits[i];
            n += 1;
        }
        if (servlen as usize) <= n {
            return EAI_OVERFLOW;
        }
        memcpy(serv, tmp.as_ptr(), n);
        *serv.add(n) = 0;
    }
    0
}

// ---------------------------------------------------------------- gethostbyname/getservbyname

static mut HOST_ADDRS: [u8; 16] = [0; 16];
static mut HOST_ADDR_LIST: [*mut u8; 2] = [core::ptr::null_mut(); 2];
static mut HOST_NAME: [u8; 256] = [0; 256];
static mut HOST_ALIASES: [*mut u8; 1] = [core::ptr::null_mut(); 1];
static mut HOST_ENT: HostEnt = HostEnt {
    h_name: core::ptr::null_mut(),
    h_aliases: core::ptr::null_mut(),
    h_addrtype: AF_INET as i32,
    h_length: 4,
    h_addr_list: core::ptr::null_mut(),
};
static mut SERV_ENT: ServEnt = ServEnt {
    s_name: core::ptr::null_mut(),
    s_aliases: core::ptr::null_mut(),
    s_port: 0,
    s_proto: core::ptr::null_mut(),
};
static mut PROTO_ENT: ProtoEnt = ProtoEnt {
    p_name: core::ptr::null_mut(),
    p_aliases: core::ptr::null_mut(),
    p_proto: 0,
};

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn gethostbyname(name: *const u8) -> *mut HostEnt {
    if name.is_null() {
        h_errno = HOST_NOT_FOUND;
        return core::ptr::null_mut();
    }
    let text = c_bytes(name);
    let bytes = if text == b"localhost" {
        [127u8, 0, 0, 1]
    } else {
        match parse_ipv4_short(text) {
            Some(v) => v,
            None => {
                h_errno = HOST_NOT_FOUND;
                return core::ptr::null_mut();
            }
        }
    };
    HOST_ADDRS[..4].copy_from_slice(&bytes);
    HOST_ADDR_LIST[0] = HOST_ADDRS.as_mut_ptr();
    HOST_ADDR_LIST[1] = core::ptr::null_mut();
    let n = text.len().min(255);
    memcpy(HOST_NAME.as_mut_ptr(), name, n);
    HOST_NAME[n] = 0;
    HOST_ENT.h_name = HOST_NAME.as_mut_ptr();
    HOST_ENT.h_aliases = HOST_ALIASES.as_mut_ptr();
    HOST_ENT.h_addrtype = AF_INET as i32;
    HOST_ENT.h_length = 4;
    HOST_ENT.h_addr_list = HOST_ADDR_LIST.as_mut_ptr();
    h_errno = 0;
    &mut HOST_ENT
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn gethostbyaddr(addr: *const u8, len: u32, family: i32) -> *mut HostEnt {
    if addr.is_null() || family != AF_INET as i32 || len < 4 {
        h_errno = HOST_NOT_FOUND;
        return core::ptr::null_mut();
    }
    memcpy(HOST_ADDRS.as_mut_ptr(), addr, 4);
    HOST_ADDR_LIST[0] = HOST_ADDRS.as_mut_ptr();
    HOST_ADDR_LIST[1] = core::ptr::null_mut();
    let text = b"localhost\0";
    memcpy(HOST_NAME.as_mut_ptr(), text.as_ptr(), text.len());
    HOST_ENT.h_name = HOST_NAME.as_mut_ptr();
    HOST_ENT.h_aliases = HOST_ALIASES.as_mut_ptr();
    HOST_ENT.h_addrtype = AF_INET as i32;
    HOST_ENT.h_length = 4;
    HOST_ENT.h_addr_list = HOST_ADDR_LIST.as_mut_ptr();
    h_errno = 0;
    &mut HOST_ENT
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn getservbyname(name: *const u8, proto: *const u8) -> *mut ServEnt {
    if name.is_null() {
        return core::ptr::null_mut();
    }
    let text = c_bytes(name);
    let pr = c_bytes(proto);
    for svc in SERVICES {
        if svc.name == text && (pr.is_empty() || svc.proto == pr) {
            let n = text.len().min(255);
            memcpy(HOST_NAME.as_mut_ptr(), name, n);
            HOST_NAME[n] = 0;
            SERV_ENT.s_name = HOST_NAME.as_mut_ptr();
            SERV_ENT.s_aliases = HOST_ALIASES.as_mut_ptr();
            SERV_ENT.s_port = svc.port.to_be() as i32;
            SERV_ENT.s_proto = if svc.proto == b"udp" { b"udp\0".as_ptr() as *mut u8 } else { b"tcp\0".as_ptr() as *mut u8 };
            return &mut SERV_ENT;
        }
    }
    core::ptr::null_mut()
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn getprotobynumber(proto: i32) -> *mut ProtoEnt {
    let (name, num): (&'static [u8], i32) = match proto {
        1 => (b"icmp\0", 1),
        6 => (b"tcp\0", 6),
        17 => (b"udp\0", 17),
        41 => (b"ipv6\0", 41),
        _ => return core::ptr::null_mut(),
    };
    PROTO_ENT.p_name = name.as_ptr() as *mut u8;
    PROTO_ENT.p_aliases = HOST_ALIASES.as_mut_ptr();
    PROTO_ENT.p_proto = num;
    &mut PROTO_ENT
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn gai_strerror(err: i32) -> *const u8 {
    let s: &[u8] = match err {
        0 => b"Success\0",
        EAI_BADFLAGS => b"Invalid flags\0",
        EAI_NONAME => b"Name or service not known\0",
        EAI_AGAIN => b"Temporary failure in name resolution\0",
        EAI_FAIL => b"Non-recoverable failure in name resolution\0",
        EAI_NODATA => b"No address associated with hostname\0",
        EAI_FAMILY => b"Address family not supported\0",
        EAI_SOCKTYPE => b"Socket type not supported\0",
        EAI_SERVICE => b"Service not supported\0",
        EAI_MEMORY => b"Memory allocation failure\0",
        EAI_SYSTEM => b"System error\0",
        EAI_OVERFLOW => b"Argument buffer overflow\0",
        _ => b"Unknown error\0",
    };
    s.as_ptr()
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn hstrerror(err: i32) -> *const u8 {
    let s: &[u8] = match err {
        HOST_NOT_FOUND => b"Unknown host\0",
        TRY_AGAIN => b"Host name lookup failure\0",
        NO_RECOVERY => b"Unknown server error\0",
        NO_DATA => b"No address associated with name\0",
        _ => b"Unknown error\0",
    };
    s.as_ptr()
}
