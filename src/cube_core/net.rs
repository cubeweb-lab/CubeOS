// Minimal polled Intel 8254x (e1000) driver. Descriptor rings and packet
// buffers live in the kernel image, which is identity mapped at 1 MiB, so
// their virtual addresses are also the physical DMA addresses.
use crate::memory;
use crate::sync::SpinLock;

const PCI_VENDOR_INTEL: u16 = 0x8086;
const PCI_DEVICE_E1000: u16 = 0x100E;

const CTRL: u32 = 0x0000;
const CTRL_RESET: u32 = 1 << 26;
const RXCTL: u32 = 0x0100;
const RXCTL_ENABLE: u32 = 1 << 1;
const RXCTL_BAM: u32 = 1 << 15;
const RXCTL_UPE: u32 = 1 << 3;
const RXCTL_MPE: u32 = 1 << 4;
const RXCONFIG: u32 = 0x0110;
const TXCTL: u32 = 0x0400;
const TXCTL_PSP: u32 = 1 << 3;
const TXCTL_ENABLE: u32 = 1 << 1;
const TXCONFIG: u32 = 0x0410;
const IMC: u32 = 0x00D8;
const RDBAL: u32 = 0x2800;
const RDBAH: u32 = 0x2804;
const RDLEN: u32 = 0x2808;
const RDH: u32 = 0x2810;
const RDT: u32 = 0x2818;
const TDBAL: u32 = 0x3800;
const TDBAH: u32 = 0x3804;
const TDLEN: u32 = 0x3808;
const TDH: u32 = 0x3810;
const TDT: u32 = 0x3818;
const RAR0_LO: u32 = 0x5400;
const RAR0_HI: u32 = 0x5404;
const STATUS_LINKUP: u32 = 1 << 1;
const STATUS: u32 = 0x0008;

const RING: usize = 32;
const PACKET: usize = 2048;
const DD: u8 = 1;
const EOP: u8 = 1 | 8; // EOP | RS (report status)

#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct RxDesc {
    addr: u64,
    length: u16,
    checksum: u16,
    status: u8,
    errors: u8,
    reserved: [u8; 2],
}

#[derive(Clone, Copy)]
#[repr(C, align(16))]
struct TxDesc {
    addr: u64,
    length: u16,
    cso: u8,
    eop: u8,
    status: u8,
    reserved: [u8; 3],
}

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Aligned([u8; PACKET]);

#[repr(C, align(16))]
struct Device {
    rx: [RxDesc; RING],
    tx: [TxDesc; RING],
    rx_buf: [Aligned; RING],
    tx_buf: [Aligned; RING],
}

static mut DEV: Device = Device {
    rx: [RxDesc { addr: 0, length: 0, checksum: 0, status: 0, errors: 0, reserved: [0; 2] }; RING],
    tx: [TxDesc { addr: 0, length: 0, cso: 0, eop: 0, status: 0, reserved: [0; 3] }; RING],
    rx_buf: [Aligned([0; PACKET]); RING],
    tx_buf: [Aligned([0; PACKET]); RING],
};

static LOCK: SpinLock = SpinLock::new();
static mut READY: bool = false;
static mut IO_BASE: u16 = 0;
static mut MMIO_BASE: u64 = 0;
static mut RX_HEAD: u32 = 0;
static mut RX_TAIL: u32 = 0;
static mut TX_NEXT: u32 = 0;
static mut MAC: [u8; 6] = [0; 6];

unsafe fn outl(port: u16, value: u32) {
    core::arch::asm!("out dx, eax", in("dx") port, in("eax") value, options(nomem, nostack));
}

unsafe fn inl(port: u16) -> u32 {
    let value: u32;
    core::arch::asm!("in eax, dx", out("eax") value, in("dx") port, options(nomem, nostack));
    value
}

unsafe fn pci_read(bus: u8, slot: u8, func: u8, offset: u32) -> u32 {
    let addr = 0x8000_0000u32 | ((bus as u32) << 16) | ((slot as u32) << 11)
        | ((func as u32) << 8) | (offset & 0xFC);
    outl(0xCF8, addr);
    inl(0xCFC)
}

unsafe fn pci_write(bus: u8, slot: u8, func: u8, offset: u32, value: u32) {
    let addr = 0x8000_0000u32 | ((bus as u32) << 16) | ((slot as u32) << 11)
        | ((func as u32) << 8) | (offset & 0xFC);
    outl(0xCF8, addr);
    outl(0xCFC, value);
}

unsafe fn read_reg(offset: u32) -> u32 {
    if IO_BASE != 0 {
        inl(IO_BASE + offset as u16)
    } else {
        core::ptr::read_volatile(memory::phys_to_virt(MMIO_BASE + offset as u64) as *const u32)
    }
}

unsafe fn write_reg(offset: u32, value: u32) {
    if IO_BASE != 0 {
        outl(IO_BASE + offset as u16, value)
    } else {
        core::ptr::write_volatile(memory::phys_to_virt(MMIO_BASE + offset as u64) as *mut u32, value)
    }
}

fn delay(count: usize) {
    for _ in 0..count {
        core::hint::spin_loop();
    }
}

/// Probes PCI for the first e1000 and brings up polled RX/TX rings.
pub fn init() -> bool {
    LOCK.lock();
    let result = unsafe { init_locked() };
    LOCK.unlock();
    result
}

unsafe fn init_locked() -> bool {
    let mut found = None;
    for slot in 0..32u8 {
        for func in 0..8u8 {
            let ids = pci_read(0, slot, func, 0);
            let vendor = ids as u16;
            let device = (ids >> 16) as u16;
            if vendor == PCI_VENDOR_INTEL && device == PCI_DEVICE_E1000 {
                found = Some((slot, func));
                break;
            }
        }
        if found.is_some() {
            break;
        }
    }
    let Some((slot, func)) = found else {
        crate::serial::send_string("[E1000] no NIC found\n");
        return false;
    };
    let bar0 = pci_read(0, slot, func, 0x10);
    let command = pci_read(0, slot, func, 0x04);
    pci_write(0, slot, func, 0x04, command | 0x7);

    if bar0 & 1 != 0 {
        IO_BASE = (bar0 & 0xFFFF_FFFC) as u16;
        MMIO_BASE = 0;
    } else {
        MMIO_BASE = (bar0 & 0xFFFF_FFF0) as u64;
        IO_BASE = 0;
    }

    write_reg(CTRL, read_reg(CTRL) | CTRL_RESET);
    delay(20_000);
    write_reg(CTRL, read_reg(CTRL) & !CTRL_RESET);
    delay(20_000);
    write_reg(IMC, 0xFFFF_FFFF);

    let dev = core::ptr::addr_of_mut!(DEV);
    let dev_phys = dev as u64;
    for i in 0..RING {
        let rx_phys = dev_phys + core::mem::offset_of!(Device, rx_buf) as u64 + (i * PACKET) as u64;
        (*dev).rx[i] = RxDesc {
            addr: rx_phys,
            length: PACKET as u16,
            checksum: 0,
            status: 0,
            errors: 0,
            reserved: [0; 2],
        };
        let tx_phys = dev_phys + core::mem::offset_of!(Device, tx_buf) as u64 + (i * PACKET) as u64;
        (*dev).tx[i] = TxDesc { addr: tx_phys, length: 0, cso: 0, eop: 0, status: DD, reserved: [0; 3] };
    }

    let rx_base = dev_phys + core::mem::offset_of!(Device, rx) as u64;
    let tx_base = dev_phys + core::mem::offset_of!(Device, tx) as u64;
    write_reg(RDBAL, rx_base as u32);
    write_reg(RDBAH, (rx_base >> 32) as u32);
    write_reg(RDLEN, (RING * core::mem::size_of::<RxDesc>()) as u32);
    write_reg(RDH, 0);
    write_reg(RDT, (RING - 1) as u32);
    write_reg(RXCONFIG, 0);
    write_reg(RXCTL, RXCTL_ENABLE | RXCTL_BAM | RXCTL_UPE | RXCTL_MPE);

    write_reg(TDBAL, tx_base as u32);
    write_reg(TDBAH, (tx_base >> 32) as u32);
    write_reg(TDLEN, (RING * core::mem::size_of::<TxDesc>()) as u32);
    write_reg(TDH, 0);
    write_reg(TDT, 0);
    write_reg(TXCONFIG, 0);
    write_reg(TXCTL, TXCTL_ENABLE | TXCTL_PSP);

    let lo = read_reg(RAR0_LO);
    let hi = read_reg(RAR0_HI);
    MAC = [
        lo as u8,
        (lo >> 8) as u8,
        (lo >> 16) as u8,
        (lo >> 24) as u8,
        hi as u8,
        (hi >> 8) as u8,
    ];
    RX_HEAD = 0;
    RX_TAIL = (RING - 1) as u32;
    TX_NEXT = 0;
    READY = true;

    crate::kprintln!(
        "[E1000] slot={} {} base=0x{:x} link={} mac={:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
        slot,
        if IO_BASE != 0 { "io" } else { "mmio" },
        if IO_BASE != 0 { IO_BASE as u64 } else { MMIO_BASE },
        read_reg(STATUS) & STATUS_LINKUP != 0,
        MAC[0], MAC[1], MAC[2], MAC[3], MAC[4], MAC[5]
    );
    true
}

pub fn is_ready() -> bool {
    unsafe { READY }
}

pub fn mac() -> Option<[u8; 6]> {
    if is_ready() {
        Some(unsafe { MAC })
    } else {
        None
    }
}

/// Polls one received frame into `out`; returns its length or 0.
pub fn receive(out: &mut [u8]) -> usize {
    if !is_ready() {
        return 0;
    }
    LOCK.lock();
    let result = unsafe {
        let dev = core::ptr::addr_of_mut!(DEV);
        let index = RX_HEAD as usize;
        let desc = &mut (*dev).rx[index];
        if desc.status & DD == 0 {
            0
        } else {
            let len = (desc.length as usize).min(out.len()).min(PACKET);
            let src = core::ptr::addr_of!((*dev).rx_buf[index].0) as *const u8;
            core::ptr::copy_nonoverlapping(src, out.as_mut_ptr(), len);
            desc.status = 0;
            desc.length = PACKET as u16;
            RX_HEAD = (RX_HEAD + 1) % RING as u32;
            RX_TAIL = (RX_TAIL + 1) % RING as u32;
            write_reg(RDH, RX_HEAD);
            write_reg(RDT, RX_TAIL);
            len
        }
    };
    LOCK.unlock();
    result
}

/// Sends one Ethernet frame; returns false when no descriptor is available.
pub fn send(frame: &[u8]) -> bool {
    if !is_ready() || frame.is_empty() || frame.len() > PACKET {
        return false;
    }
    LOCK.lock();
    let result = unsafe {
        let dev = core::ptr::addr_of_mut!(DEV);
        let index = TX_NEXT as usize;
        let desc = &mut (*dev).tx[index];
        if desc.status & DD == 0 {
            false
        } else {
            let dst = core::ptr::addr_of_mut!((*dev).tx_buf[index].0) as *mut u8;
            core::ptr::copy_nonoverlapping(frame.as_ptr(), dst, frame.len());
            desc.length = frame.len() as u16;
            desc.cso = 0;
            desc.eop = EOP;
            desc.status = 0;
            TX_NEXT = (TX_NEXT + 1) % RING as u32;
            write_reg(TDT, TX_NEXT);
            true
        }
    };
    LOCK.unlock();
    result
}

const IPC_SIZE: usize = 256;
pub const IPC_BUFFER_SIZE: usize = IPC_SIZE;

static mut REQUEST: [u8; IPC_SIZE] = [0; IPC_SIZE];
static mut REQUEST_LEN: usize = 0;
static mut RESULT: [u8; IPC_SIZE] = [0; IPC_SIZE];
static mut RESULT_LEN: usize = 0;

/// Called by csh: queue a command for netd.
pub fn set_request(data: &[u8]) -> bool {
    if data.is_empty() || data.len() > IPC_SIZE {
        return false;
    }
    LOCK.lock();
    unsafe {
        REQUEST[..data.len()].copy_from_slice(data);
        REQUEST_LEN = data.len();
    }
    LOCK.unlock();
    true
}

/// Called by netd: take and clear the pending command.
pub fn take_request(out: &mut [u8]) -> usize {
    LOCK.lock();
    let len = unsafe {
        let len = REQUEST_LEN.min(out.len());
        out[..len].copy_from_slice(&REQUEST[..len]);
        REQUEST_LEN = 0;
        len
    };
    LOCK.unlock();
    len
}

/// Called by netd: publish a result line.
pub fn set_result(data: &[u8]) -> bool {
    if data.len() > IPC_SIZE {
        return false;
    }
    LOCK.lock();
    unsafe {
        RESULT[..data.len()].copy_from_slice(data);
        RESULT_LEN = data.len();
    }
    LOCK.unlock();
    true
}

/// Called by csh: take and clear the result.
pub fn take_result(out: &mut [u8]) -> usize {
    LOCK.lock();
    let len = unsafe {
        let len = RESULT_LEN.min(out.len());
        out[..len].copy_from_slice(&RESULT[..len]);
        RESULT_LEN = 0;
        len
    };
    LOCK.unlock();
    len
}
