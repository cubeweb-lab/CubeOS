// Хост-тесты сетевого слоя qlibc: адреса, netdb и loopback-сокеты.
// Редактировал: CubeDev

use qlibc::net;
use qlibc::net::{AddrInfo, InAddr, SockAddrIn, SockAddrIn6};

#[test]
fn test_inet_pton_ntop() {
    unsafe {
        let mut buf = [0u8; 16];
        assert_eq!(net::inet_pton(net::AF_INET as i32, b"192.168.1.42\0".as_ptr(), buf.as_mut_ptr()), 1);
        assert_eq!(&buf[..4], &[192, 168, 1, 42]);
        let mut text = [0u8; 32];
        let ret = net::inet_ntop(net::AF_INET as i32, buf.as_ptr(), text.as_mut_ptr(), text.len() as u32);
        assert!(!ret.is_null());
        assert_eq!(core::ffi::CStr::from_ptr(text.as_ptr() as *const i8).to_bytes(), b"192.168.1.42");

        let mut v6 = [0u8; 16];
        assert_eq!(net::inet_pton(net::AF_INET6 as i32, b"2001:db8::1\0".as_ptr(), v6.as_mut_ptr()), 1);
        let mut t6 = [0u8; 64];
        assert!(!net::inet_ntop(net::AF_INET6 as i32, v6.as_ptr(), t6.as_mut_ptr(), t6.len() as u32).is_null());
        assert_eq!(core::ffi::CStr::from_ptr(t6.as_ptr() as *const i8).to_bytes(), b"2001:db8::1");

        let mut loop6 = [0u8; 16];
        assert_eq!(net::inet_pton(net::AF_INET6 as i32, b"::1\0".as_ptr(), loop6.as_mut_ptr()), 1);
        assert!(!net::inet_ntop(net::AF_INET6 as i32, loop6.as_ptr(), t6.as_mut_ptr(), t6.len() as u32).is_null());
        assert_eq!(core::ffi::CStr::from_ptr(t6.as_ptr() as *const i8).to_bytes(), b"::1");
    }
}

#[test]
fn test_inet_aton_and_ntoa() {
    unsafe {
        let mut a = InAddr { s_addr: 0 };
        assert_eq!(net::inet_aton(b"127.0.0.1\0".as_ptr(), &mut a), 1);
        assert_eq!(a.s_addr.to_ne_bytes(), [127, 0, 0, 1]);
        let s = net::inet_ntoa(a);
        assert_eq!(core::ffi::CStr::from_ptr(s as *const i8).to_bytes(), b"127.0.0.1");
        assert_eq!(net::inet_addr(b"10.0.0.1\0".as_ptr()), u32::from_ne_bytes([10, 0, 0, 1]));
    }
}

#[test]
fn test_getaddrinfo_numeric() {
    unsafe {
        let mut res: *mut AddrInfo = core::ptr::null_mut();
        let rc = net::getaddrinfo(b"127.0.0.1\0".as_ptr(), b"80\0".as_ptr(), core::ptr::null(), &mut res);
        assert_eq!(rc, 0);
        assert!(!res.is_null());
        let ai = &*res;
        assert_eq!(ai.ai_family, net::AF_INET as i32);
        assert_eq!(ai.ai_socktype, net::SOCK_STREAM);
        let sin = &*(ai.ai_addr as *const SockAddrIn);
        assert_eq!(u16::from_be(sin.sin_port), 80);
        assert_eq!(sin.sin_addr.s_addr.to_ne_bytes(), [127, 0, 0, 1]);

        let mut host = [0u8; 64];
        let mut serv = [0u8; 16];
        let rc = net::getnameinfo(
            ai.ai_addr,
            ai.ai_addrlen,
            host.as_mut_ptr(),
            host.len() as u32,
            serv.as_mut_ptr(),
            serv.len() as u32,
            net::NI_NUMERICHOST | net::NI_NUMERICSERV,
        );
        assert_eq!(rc, 0);
        assert_eq!(core::ffi::CStr::from_ptr(host.as_ptr() as *const i8).to_bytes(), b"127.0.0.1");
        assert_eq!(core::ffi::CStr::from_ptr(serv.as_ptr() as *const i8).to_bytes(), b"80");
        net::freeaddrinfo(res);

        // IPv6
        let mut res6: *mut AddrInfo = core::ptr::null_mut();
        let rc = net::getaddrinfo(b"::1\0".as_ptr(), b"https\0".as_ptr(), core::ptr::null(), &mut res6);
        assert_eq!(rc, 0);
        let ai6 = &*res6;
        assert_eq!(ai6.ai_family, net::AF_INET6 as i32);
        let sin6 = &*(ai6.ai_addr as *const SockAddrIn6);
        assert_eq!(u16::from_be(sin6.sin6_port), 443);
        net::freeaddrinfo(res6);
    }
}

#[test]
fn test_socketpair_stream() {
    unsafe {
        let mut sv = [0i32; 2];
        assert_eq!(net::socketpair(net::AF_UNIX as i32, net::SOCK_STREAM, 0, sv.as_mut_ptr()), 0);
        let msg = b"hello cube";
        assert_eq!(net::send(sv[0], msg.as_ptr(), msg.len(), 0), msg.len() as isize);
        let mut out = [0u8; 32];
        assert_eq!(net::recv(sv[1], out.as_mut_ptr(), out.len(), 0), msg.len() as isize);
        assert_eq!(&out[..msg.len()], msg);
        assert_eq!(net::shutdown(sv[0], net::SHUT_WR), 0);
        // После shutdown записи чтение возвращает конец файла.
        assert_eq!(net::recv(sv[1], out.as_mut_ptr(), out.len(), 0), 0);
        assert_eq!(qlibc::unistd::close(sv[0]), 0);
        assert_eq!(qlibc::unistd::close(sv[1]), 0);
    }
}

#[test]
fn test_tcp_loopback_connect_accept() {
    unsafe {
        let srv = net::socket(net::AF_INET as i32, net::SOCK_STREAM, 0);
        assert!(srv >= 0);
        let mut sa = SockAddrIn {
            sin_family: net::AF_INET,
            sin_port: 0,
            sin_addr: InAddr { s_addr: 0 },
            sin_zero: [0; 8],
        };
        assert_eq!(net::bind(srv, &sa as *const _ as *const u8, 16), 0);
        assert_eq!(net::listen(srv, 4), 0);
        let mut sl = 16u32;
        assert_eq!(net::getsockname(srv, &mut sa as *mut _ as *mut u8, &mut sl), 0);
        assert_ne!(u16::from_be(sa.sin_port), 0);
        sa.sin_addr.s_addr = u32::from_ne_bytes([127, 0, 0, 1]);

        let cli = net::socket(net::AF_INET as i32, net::SOCK_STREAM, 0);
        assert!(cli >= 0);
        assert_eq!(net::connect(cli, &sa as *const _ as *const u8, 16), 0);

        let mut peer = [0u8; 16];
        let mut peer_len = 16u32;
        let conn = net::accept(srv, peer.as_mut_ptr(), &mut peer_len);
        assert!(conn >= 0);

        let req = b"GET / HTTP/1.0\r\n\r\n";
        assert_eq!(net::send(cli, req.as_ptr(), req.len(), 0), req.len() as isize);
        let mut buf = [0u8; 64];
        assert_eq!(net::recv(conn, buf.as_mut_ptr(), buf.len(), 0), req.len() as isize);
        assert_eq!(&buf[..req.len()], req);

        let resp = b"HTTP/1.0 200 OK\r\n\r\n";
        assert_eq!(net::send(conn, resp.as_ptr(), resp.len(), 0), resp.len() as isize);
        assert_eq!(net::recv(cli, buf.as_mut_ptr(), buf.len(), 0), resp.len() as isize);
        assert_eq!(&buf[..resp.len()], resp);

        assert_eq!(qlibc::unistd::close(cli), 0);
        assert_eq!(qlibc::unistd::close(conn), 0);
        assert_eq!(qlibc::unistd::close(srv), 0);
    }
}

#[test]
fn test_udp_loopback() {
    unsafe {
        let rx = net::socket(net::AF_INET as i32, net::SOCK_DGRAM, 0);
        assert!(rx >= 0);
        let mut sa = SockAddrIn {
            sin_family: net::AF_INET,
            sin_port: 0,
            sin_addr: InAddr { s_addr: 0 },
            sin_zero: [0; 8],
        };
        assert_eq!(net::bind(rx, &sa as *const _ as *const u8, 16), 0);
        let mut sl = 16u32;
        assert_eq!(net::getsockname(rx, &mut sa as *mut _ as *mut u8, &mut sl), 0);
        sa.sin_addr.s_addr = u32::from_ne_bytes([127, 0, 0, 1]);

        let tx = net::socket(net::AF_INET as i32, net::SOCK_DGRAM, 0);
        let msg = b"ping";
        assert_eq!(
            net::sendto(tx, msg.as_ptr(), msg.len(), 0, &sa as *const _ as *const u8, 16),
            msg.len() as isize
        );
        let mut buf = [0u8; 32];
        let mut src = [0u8; 16];
        let mut src_len = 16u32;
        assert_eq!(net::recvfrom(rx, buf.as_mut_ptr(), buf.len(), 0, src.as_mut_ptr(), &mut src_len), msg.len() as isize);
        assert_eq!(&buf[..msg.len()], msg);
        assert_eq!(src_len, 16);
        qlibc::unistd::close(tx);
        qlibc::unistd::close(rx);
    }
}

#[test]
fn test_external_address_unreachable() {
    unsafe {
        let s = net::socket(net::AF_INET as i32, net::SOCK_STREAM, 0);
        assert!(s >= 0);
        let sa = SockAddrIn {
            sin_family: net::AF_INET,
            sin_port: 80u16.to_be(),
            sin_addr: InAddr { s_addr: u32::from_ne_bytes([93, 184, 216, 34]) },
            sin_zero: [0; 8],
        };
        assert_eq!(net::connect(s, &sa as *const _ as *const u8, 16), -1);
        assert_eq!(qlibc::errno::get_errno(), qlibc::errno::ENETUNREACH);
        qlibc::unistd::close(s);
    }
}
