#![no_std]
#![no_main]

use cube_syscall as sys;
use smoltcp::iface::{Config, Interface, SocketSet, SocketStorage};
use smoltcp::phy::{Device, DeviceCapabilities, Medium, RxToken, TxToken};
use smoltcp::time::Instant;
use smoltcp::wire::{EthernetAddress, HardwareAddress, IpAddress, IpCidr, Ipv4Address};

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

#[no_mangle]
pub extern "C" fn _start() -> ! {
    sys::write(sys::STDOUT, b"[netd] starting smoltcp stack\n");
    if !sys::net::init() {
        sys::write(sys::STDERR, b"[netd] no e1000 controller\n");
        sys::exit(1);
    }
    let mac = match sys::net::mac() {
        Some(mac) => mac,
        None => {
            sys::write(sys::STDERR, b"[netd] cannot read MAC\n");
            sys::exit(1);
        }
    };

    let config = Config::new(HardwareAddress::Ethernet(EthernetAddress(mac)));
    let mut device = CubePhy;
    let mut iface = Interface::new(config, &mut device, Instant::ZERO);
    iface.update_ip_addrs(|addrs| {
        addrs
            .push(IpCidr::new(
                IpAddress::v4(10, 0, 2, 15),
                24,
            ))
            .unwrap();
    });
    let mut storage = [SocketStorage::EMPTY; 4];
    let mut sockets = SocketSet::new(&mut storage[..]);

    sys::write(sys::STDOUT, b"[netd] 10.0.2.15/24 ready\n");
    loop {
        let now = Instant::from_millis(sys::uptime_ms() as i64);
        iface.poll(now, &mut device, &mut sockets);
        core::hint::spin_loop();
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    sys::write(sys::STDERR, b"[netd] panic\n");
    sys::exit(1)
}
