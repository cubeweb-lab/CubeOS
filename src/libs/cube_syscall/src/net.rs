// User-space wrappers around the kernel network syscalls.
const SYS_NET_INIT: usize = 105;
const SYS_NET_RX: usize = 106;
const SYS_NET_TX: usize = 107;
const SYS_NET_MAC: usize = 108;
const SYS_NET_REQUEST: usize = 110;
const SYS_NET_TAKE_REQUEST: usize = 111;
const SYS_NET_RESULT: usize = 112;
const SYS_NET_TAKE_RESULT: usize = 113;

pub const PACKET_SIZE: usize = 2048;

#[inline]
fn syscall2(num: usize, a: usize, b: usize) -> usize {
    unsafe {
        let ret: usize;
        core::arch::asm!(
            "syscall",
            inlateout("rax") num => ret,
            in("rdi") a,
            in("rsi") b,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack)
        );
        ret
    }
}

#[inline]
fn syscall1(num: usize, a: usize) -> usize {
    unsafe {
        let ret: usize;
        core::arch::asm!(
            "syscall",
            inlateout("rax") num => ret,
            in("rdi") a,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack)
        );
        ret
    }
}

/// (Re)initializes the e1000 NIC. Returns `false` when no controller is present.
pub fn init() -> bool {
    syscall0(SYS_NET_INIT) == 0
}

#[inline]
fn syscall0(num: usize) -> usize {
    unsafe {
        let ret: usize;
        core::arch::asm!(
            "syscall",
            inlateout("rax") num => ret,
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack)
        );
        ret
    }
}

/// Copies one received frame into `buf`; returns 0 when the RX ring is empty.
pub fn receive(buf: &mut [u8]) -> usize {
    if buf.is_empty() || buf.len() > PACKET_SIZE {
        return 0;
    }
    syscall2(SYS_NET_RX, buf.as_mut_ptr() as usize, buf.len())
}

/// Sends one Ethernet frame. Returns `false` when the TX ring is busy.
pub fn send(frame: &[u8]) -> bool {
    if frame.is_empty() || frame.len() > PACKET_SIZE {
        return false;
    }
    syscall2(SYS_NET_TX, frame.as_ptr() as usize, frame.len()) == 0
}

/// Reads the NIC MAC address from the e1000 EEPROM.
pub fn mac() -> Option<[u8; 6]> {
    let mut out = [0u8; 6];
    if syscall1(SYS_NET_MAC, out.as_mut_ptr() as usize) != 0 {
        return None;
    }
    Some(out)
}

/// Queues a command (for example `ping <host>`) for netd.
pub fn request(cmd: &[u8]) -> bool {
    syscall2(SYS_NET_REQUEST, cmd.as_ptr() as usize, cmd.len()) == 0
}

/// Takes a pending command in netd.
pub fn take_request(buf: &mut [u8]) -> usize {
    syscall2(SYS_NET_TAKE_REQUEST, buf.as_mut_ptr() as usize, buf.len())
}

/// Publishes a result line from netd.
pub fn publish_result(data: &[u8]) -> bool {
    syscall2(SYS_NET_RESULT, data.as_ptr() as usize, data.len()) == 0
}

/// Takes a result line in csh.
pub fn take_result(buf: &mut [u8]) -> usize {
    syscall2(SYS_NET_TAKE_RESULT, buf.as_mut_ptr() as usize, buf.len())
}
