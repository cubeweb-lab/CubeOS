#![no_std]
#![no_main]

use cube_syscall as sys;

#[repr(C)]
struct DrvMeta {
    magic: [u8; 8],
    version: u32,
    abi: u32,
    flags: u32,
    name: [u8; 32],
    description: [u8; 64],
    reserved: [u8; 12],
}

const fn padded<const N: usize>(text: &[u8]) -> [u8; N] {
    let mut out = [0u8; N];
    let mut i = 0;
    while i < text.len() {
        out[i] = text[i];
        i += 1;
    }
    out
}

#[used]
#[link_section = ".drvmeta"]
static META: DrvMeta = DrvMeta {
    magic: *b"CUBEDRV\0",
    version: 1,
    abi: 1,
    flags: 0,
    name: padded(b"net_e1000"),
    description: padded(b"Intel 8254x polled network driver"),
    reserved: [0; 12],
};

#[no_mangle]
pub extern "C" fn _start() -> ! {
    sys::write(sys::STDOUT, b"[net_e1000] probing PCI\n");
    if !sys::net::init() {
        sys::write(sys::STDERR, b"[net_e1000] no e1000 controller\n");
        sys::exit(1);
    }
    if let Some(mac) = sys::net::mac() {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut text = [0u8; 17];
        for (i, byte) in mac.iter().enumerate() {
            if i > 0 {
                text[i * 3 - 1] = b':';
            }
            text[i * 3] = HEX[(byte >> 4) as usize];
            text[i * 3 + 1] = HEX[(byte & 0xF) as usize];
        }
        text[16] = b'\n';
        sys::write(sys::STDOUT, b"[net_e1000] MAC ");
        sys::write(sys::STDOUT, &text);
    }
    loop {
        core::hint::spin_loop();
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    sys::write(sys::STDERR, b"[net_e1000] panic\n");
    sys::exit(1)
}
