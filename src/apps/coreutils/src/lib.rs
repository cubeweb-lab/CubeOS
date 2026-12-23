#![no_std]
#![allow(static_mut_refs)]

extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::alloc::{GlobalAlloc, Layout};
use cube_syscall as sys;

const S_IFMT: u32 = 0o170000;
const S_IFCHR: u32 = 0o020000;
const S_IFDIR: u32 = 0o040000;

struct QlibcAlloc;

unsafe impl GlobalAlloc for QlibcAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.align() <= 16 {
            qlibc::stdlib::malloc(layout.size())
        } else {
            let mut ptr: *mut u8 = core::ptr::null_mut();
            if qlibc::stdlib::posix_memalign(&mut ptr, layout.align(), layout.size()) == 0 {
                ptr
            } else {
                core::ptr::null_mut()
            }
        }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, _layout: Layout) {
        qlibc::stdlib::free(ptr);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if layout.align() <= 16 {
            qlibc::stdlib::realloc(ptr, new_size)
        } else {
            let new_ptr = self.alloc(Layout::from_size_align_unchecked(new_size, layout.align()));
            if !new_ptr.is_null() {
                core::ptr::copy_nonoverlapping(ptr, new_ptr, layout.size().min(new_size));
                self.dealloc(ptr, layout);
            }
            new_ptr
        }
    }
}

#[global_allocator]
static ALLOC: QlibcAlloc = QlibcAlloc;

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    err("coreutils: panic\n");
    sys::exit(1)
}

#[macro_export]
macro_rules! entry {
    ($main:path) => {
        #[no_mangle]
        extern "C" fn __coreutils_entry(argc: usize, argv: *const *const u8) -> ! {
            $crate::run($main, argc, argv)
        }

        #[unsafe(naked)]
        #[no_mangle]
        pub extern "C" fn _start() -> ! {
            core::arch::naked_asm!(
                "mov rdi, [rsp]",
                "lea rsi, [rsp + 8]",
                "and rsp, -16",
                "call {entry}",
                entry = sym __coreutils_entry,
            );
        }
    };
}

fn collect_args(argc: usize, argv: *const *const u8) -> Vec<String> {
    let mut args = Vec::new();
    if argv.is_null() {
        return args;
    }
    for i in 0..argc {
        let ptr = unsafe { *argv.add(i) };
        if ptr.is_null() {
            continue;
        }
        let mut len = 0usize;
        unsafe {
            while *ptr.add(len) != 0 && len < 4096 {
                len += 1;
            }
            let bytes = core::slice::from_raw_parts(ptr, len);
            args.push(String::from_utf8_lossy(bytes).into_owned());
        }
    }
    args
}

pub fn run(main: fn(&[String]) -> i32, argc: usize, argv: *const *const u8) -> ! {
    let args = collect_args(argc, argv);
    let code = if args.is_empty() {
        main(&[])
    } else {
        main(&args[1..])
    };
    sys::exit(code as usize)
}

pub fn error_text(code: i32) -> &'static str {
    match code.abs() {
        0 => "Success",
        1 => "Operation not permitted",
        2 => "No such file or directory",
        3 => "No such process",
        4 => "Interrupted system call",
        5 => "Input/output error",
        6 => "No such device or address",
        7 => "Argument list too long",
        8 => "Exec format error",
        9 => "Bad file descriptor",
        10 => "No child processes",
        11 => "Resource temporarily unavailable",
        12 => "Cannot allocate memory",
        13 => "Permission denied",
        14 => "Bad address",
        16 => "Device or resource busy",
        17 => "File exists",
        19 => "No such device",
        20 => "Not a directory",
        21 => "Is a directory",
        22 => "Invalid argument",
        24 => "Too many open files",
        28 => "No space left on device",
        32 => "Broken pipe",
        38 => "Function is not implemented",
        39 => "Directory not empty",
        _ => "Unknown error",
    }
}

pub fn syscall_errno(ret: isize) -> i32 {
    if ret < 0 {
        let code = -ret;
        if code > 0 && code < 256 { code as i32 } else { 5 }
    } else {
        0
    }
}

fn is_tty(fd: usize) -> bool {
    let mut st = sys::KernelStat::default();
    if sys::fstat(fd, &mut st) == 0 {
        (st.st_mode & S_IFMT) == S_IFCHR
    } else {
        fd <= 2
    }
}

fn write_all(fd: usize, buf: &[u8]) -> bool {
    let mut written = 0usize;
    while written < buf.len() {
        let n = sys::write(fd, &buf[written..]);
        if n <= 0 {
            return false;
        }
        written += n as usize;
    }
    true
}

fn emit_fd(fd: usize, bytes: &[u8]) {
    if bytes.is_empty() {
        return;
    }
    if !is_tty(fd) {
        write_all(fd, bytes);
        return;
    }
    let mut start = 0usize;
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'\n' {
            write_all(fd, &bytes[start..i]);
            write_all(fd, b"\r\n");
            start = i + 1;
        }
    }
    if start < bytes.len() {
        write_all(fd, &bytes[start..]);
    }
}

pub fn out(s: &str) {
    emit_fd(sys::STDOUT, s.as_bytes());
}

pub fn err(s: &str) {
    emit_fd(sys::STDERR, s.as_bytes());
}

fn perror_cmd(cmd: &str, target: Option<&str>, code: i32) {
    let mut msg = String::new();
    msg.push_str(cmd);
    if let Some(t) = target {
        if t != cmd && !t.is_empty() {
            msg.push_str(": ");
            msg.push_str(t);
        }
    }
    msg.push_str(": ");
    msg.push_str(error_text(code));
    msg.push('\n');
    err(&msg);
}

fn print_i64(mut val: i64) {
    if val < 0 {
        out("-");
        val = val.wrapping_neg();
    }
    let mut buf = [0u8; 20];
    let mut idx = buf.len();
    if val == 0 {
        idx -= 1;
        buf[idx] = b'0';
    } else {
        while val > 0 && idx > 0 {
            idx -= 1;
            buf[idx] = b'0' + (val % 10) as u8;
            val /= 10;
        }
    }
    out(core::str::from_utf8(&buf[idx..]).unwrap_or("?"));
}

fn print_f64(val: f64) {
    if val.is_nan() {
        out("NaN");
        return;
    }
    let scaled = qlibc::libm::round(val * 10000.0) as i64;
    let abs_scaled = if scaled < 0 {
        out("-");
        scaled.wrapping_neg()
    } else {
        scaled
    };
    print_i64(abs_scaled / 10000);
    out(".");
    let frac = [
        b'0' + ((abs_scaled / 1000) % 10) as u8,
        b'0' + ((abs_scaled / 100) % 10) as u8,
        b'0' + ((abs_scaled / 10) % 10) as u8,
        b'0' + (abs_scaled % 10) as u8,
    ];
    out(core::str::from_utf8(&frac).unwrap_or("0000"));
}

fn read_file_string(path: &str) -> Result<String, i32> {
    let fd = sys::open(path.as_bytes(), sys::O_RDONLY);
    if fd < 0 {
        return Err(syscall_errno(fd));
    }
    let mut data: Vec<u8> = Vec::new();
    let mut buf = [0u8; 512];
    loop {
        let n = sys::read(fd as usize, &mut buf);
        if n < 0 {
            let e = syscall_errno(n);
            sys::close(fd as usize);
            return Err(e);
        }
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n as usize]);
        if data.len() > 65536 {
            break;
        }
    }
    sys::close(fd as usize);
    Ok(String::from_utf8_lossy(&data).into_owned())
}

fn escape_bytes(text: &str, out: &mut Vec<u8>) {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'\\' {
            out.push(bytes[i]);
            i += 1;
            continue;
        }
        i += 1;
        if i >= bytes.len() {
            out.push(b'\\');
            break;
        }
        match bytes[i] {
            b'n' => { out.push(b'\n'); i += 1; }
            b'r' => { out.push(b'\r'); i += 1; }
            b't' => { out.push(b'\t'); i += 1; }
            b'a' => { out.push(0x07); i += 1; }
            b'b' => { out.push(0x08); i += 1; }
            b'f' => { out.push(0x0c); i += 1; }
            b'v' => { out.push(0x0b); i += 1; }
            b'e' | b'E' => { out.push(0x1b); i += 1; }
            b'\\' => { out.push(b'\\'); i += 1; }
            b'x' => {
                i += 1;
                let mut val = 0u8;
                let mut digits = 0;
                while i < bytes.len() && digits < 2 {
                    let d = match bytes[i] {
                        b'0'..=b'9' => bytes[i] - b'0',
                        b'a'..=b'f' => bytes[i] - b'a' + 10,
                        b'A'..=b'F' => bytes[i] - b'A' + 10,
                        _ => break,
                    };
                    val = val.wrapping_mul(16).wrapping_add(d);
                    digits += 1;
                    i += 1;
                }
                out.push(val);
            }
            b'0'..=b'7' => {
                let mut val = 0u8;
                let mut digits = 0;
                while i < bytes.len() && digits < 3 && (b'0'..=b'7').contains(&bytes[i]) {
                    val = val.wrapping_mul(8).wrapping_add(bytes[i] - b'0');
                    digits += 1;
                    i += 1;
                }
                out.push(val);
            }
            b'c' => {
                if i + 1 < bytes.len() {
                    out.push(bytes[i + 1]);
                }
                break;
            }
            other => { out.push(other); i += 1; }
        }
    }
}

fn print_escaped_format(format_str: &str, args: &[String]) {
    let bytes = format_str.as_bytes();
    let mut outbuf = Vec::new();
    let mut arg_idx = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            let start = i;
            i += 1;
            if i >= bytes.len() {
                outbuf.push(b'\\');
                break;
            }
            match bytes[i] {
                b'n' => { outbuf.push(b'\n'); i += 1; }
                b'r' => { outbuf.push(b'\r'); i += 1; }
                b't' => { outbuf.push(b'\t'); i += 1; }
                b'e' | b'E' => { outbuf.push(0x1b); i += 1; }
                b'\\' => { outbuf.push(b'\\'); i += 1; }
                b'x' => {
                    i += 1;
                    let mut val = 0u8;
                    let mut digits = 0;
                    while i < bytes.len() && digits < 2 {
                        let d = match bytes[i] {
                            b'0'..=b'9' => bytes[i] - b'0',
                            b'a'..=b'f' => bytes[i] - b'a' + 10,
                            b'A'..=b'F' => bytes[i] - b'A' + 10,
                            _ => break,
                        };
                        val = val.wrapping_mul(16).wrapping_add(d);
                        digits += 1;
                        i += 1;
                    }
                    outbuf.push(val);
                }
                b'0' => {
                    i += 1;
                    let mut val = 0u8;
                    let mut digits = 0;
                    while i < bytes.len() && digits < 3 && (b'0'..=b'7').contains(&bytes[i]) {
                        val = val.wrapping_mul(8).wrapping_add(bytes[i] - b'0');
                        digits += 1;
                        i += 1;
                    }
                    outbuf.push(val);
                }
                _ => {
                    outbuf.extend_from_slice(&bytes[start..i]);
                    i += 1;
                }
            }
            continue;
        }
        if bytes[i] != b'%' {
            outbuf.push(bytes[i]);
            i += 1;
            continue;
        }
        i += 1;
        if i >= bytes.len() {
            outbuf.push(b'%');
            break;
        }
        if bytes[i] == b'%' {
            outbuf.push(b'%');
            i += 1;
            continue;
        }
        while i < bytes.len() && matches!(bytes[i], b'-' | b'+' | b'0' | b' ' | b'#' | b'.' | b'0'..=b'9' | b'l' | b'h') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let spec = bytes[i];
        i += 1;
        let arg = args.get(arg_idx).map(|s| s.as_str()).unwrap_or("");
        if spec != b'%' {
            arg_idx += 1;
        }
        match spec {
            b's' => outbuf.extend_from_slice(arg.as_bytes()),
            b'c' => {
                if let Some(c) = arg.as_bytes().first() {
                    outbuf.push(*c);
                }
            }
            b'd' | b'i' => {
                let n = arg.parse::<i64>().unwrap_or(0);
                outbuf.extend_from_slice(n.to_string().as_bytes());
            }
            b'u' => {
                let n = arg.parse::<u64>().unwrap_or(0);
                outbuf.extend_from_slice(n.to_string().as_bytes());
            }
            b'x' => {
                let n = u64::from_str_radix(arg, 16).unwrap_or(0);
                outbuf.extend_from_slice(format!("{:x}", n).as_bytes());
            }
            b'X' => {
                let n = u64::from_str_radix(arg, 16).unwrap_or(0);
                outbuf.extend_from_slice(format!("{:X}", n).as_bytes());
            }
            b'o' => {
                let n = u64::from_str_radix(arg, 8).unwrap_or(0);
                outbuf.extend_from_slice(format!("{:o}", n).as_bytes());
            }
            other => {
                outbuf.push(other);
            }
        }
    }
    emit_fd(sys::STDOUT, &outbuf);
}

fn stat_path(path: &str) -> Option<sys::KernelStat> {
    let mut st = sys::KernelStat::default();
    if sys::stat(path.as_bytes(), &mut st) == 0 {
        Some(st)
    } else {
        None
    }
}

fn is_dir_path(path: &str) -> bool {
    stat_path(path)
        .map(|st| (st.st_mode & S_IFMT) == S_IFDIR)
        .unwrap_or(false)
}

fn join_path(base: &str, name: &str) -> String {
    if base.ends_with('/') {
        format!("{}{}", base, name)
    } else {
        format!("{}/{}", base, name)
    }
}

fn basename(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    trimmed.rsplit('/').next().unwrap_or(trimmed)
}

fn list_dir(path: &str) -> Result<Vec<String>, i32> {
    let fd = sys::open(path.as_bytes(), sys::O_RDONLY | sys::O_DIRECTORY);
    if fd < 0 {
        return Err(syscall_errno(fd));
    }
    let mut names = Vec::new();
    let mut buf = [0u8; 2048];
    loop {
        let n = sys::getdents(fd as usize, &mut buf);
        if n < 0 {
            let e = syscall_errno(n);
            sys::close(fd as usize);
            return Err(e);
        }
        if n == 0 {
            break;
        }
        let n = n as usize;
        let mut off = 0usize;
        while off + 19 <= n {
            let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
            if reclen < 20 || off + reclen > n {
                break;
            }
            let rec = &buf[off..off + reclen];
            let name_len = rec[19..].iter().position(|&b| b == 0).unwrap_or(rec.len() - 19);
            if name_len > 0 {
                let name = String::from_utf8_lossy(&rec[19..19 + name_len]).into_owned();
                if name != "." && name != ".." {
                    names.push(name);
                }
            }
            off += reclen;
        }
    }
    sys::close(fd as usize);
    Ok(names)
}

fn copy_file(src: &str, dst: &str) -> i32 {
    let input = sys::open(src.as_bytes(), sys::O_RDONLY);
    if input < 0 {
        perror_cmd("cp", Some(src), syscall_errno(input));
        return 1;
    }
    let output = sys::open(dst.as_bytes(), sys::O_WRONLY | sys::O_CREAT | sys::O_TRUNC);
    if output < 0 {
        sys::close(input as usize);
        perror_cmd("cp", Some(dst), syscall_errno(output));
        return 1;
    }
    let mut buf = [0u8; 512];
    let mut status = 0;
    loop {
        let n = sys::read(input as usize, &mut buf);
        if n < 0 {
            perror_cmd("cp", Some(src), syscall_errno(n));
            status = 1;
            break;
        }
        if n == 0 {
            break;
        }
        let n = n as usize;
        if sys::write(output as usize, &buf[..n]) != n as isize {
            err("cp: No space left on device\n");
            status = 1;
            break;
        }
    }
    sys::close(output as usize);
    sys::close(input as usize);
    status
}

fn copy_recursive(src: &str, dst: &str, recursive: bool) -> i32 {
    let st = match stat_path(src) {
        Some(s) => s,
        None => {
            perror_cmd("cp", Some(src), 2);
            return 1;
        }
    };
    if (st.st_mode & S_IFMT) == S_IFDIR {
        if !recursive {
            perror_cmd("cp", Some(src), 21);
            return 1;
        }
        let ret = sys::mkdir(dst.as_bytes(), 0o755);
        if ret < 0 {
            let code = syscall_errno(ret);
            if code != 17 || !is_dir_path(dst) {
                perror_cmd("cp", Some(dst), code);
                return 1;
            }
        }
        let names = match list_dir(src) {
            Ok(n) => n,
            Err(e) => {
                perror_cmd("cp", Some(src), e);
                return 1;
            }
        };
        let mut status = 0;
        for name in names {
            let child_src = join_path(src, &name);
            let child_dst = join_path(dst, &name);
            if copy_recursive(&child_src, &child_dst, recursive) != 0 {
                status = 1;
            }
        }
        status
    } else {
        copy_file(src, dst)
    }
}

fn remove_recursive(path: &str, recursive: bool, force: bool) -> i32 {
    let st = match stat_path(path) {
        Some(s) => s,
        None => {
            if force { return 0; }
            perror_cmd("rm", Some(path), 2);
            return 1;
        }
    };
    if (st.st_mode & S_IFMT) == S_IFDIR {
        if !recursive {
            perror_cmd("rm", Some(path), 21);
            return 1;
        }
        let names = match list_dir(path) {
            Ok(n) => n,
            Err(e) => {
                if force && e == 2 { return 0; }
                perror_cmd("rm", Some(path), e);
                return 1;
            }
        };
        let mut status = 0;
        for name in names {
            let child = join_path(path, &name);
            if remove_recursive(&child, true, force) != 0 {
                status = 1;
            }
        }
        let ret = sys::rmdir(path.as_bytes());
        if ret < 0 {
            let code = syscall_errno(ret);
            if !(force && code == 2) {
                perror_cmd("rm", Some(path), code);
                status = 1;
            }
        }
        status
    } else {
        let ret = sys::unlink(path.as_bytes());
        if ret < 0 {
            let code = syscall_errno(ret);
            if !(force && code == 2) {
                perror_cmd("rm", Some(path), code);
                return 1;
            }
        }
        0
    }
}

pub fn echo_main(args: &[String]) -> i32 {
    let mut newline = true;
    let mut escapes = false;
    let mut idx = 0usize;
    while idx < args.len() {
        match args[idx].as_str() {
            "-n" => { newline = false; idx += 1; }
            "-e" => { escapes = true; idx += 1; }
            "-E" => { escapes = false; idx += 1; }
            "--" => { idx += 1; break; }
            _ => break,
        }
    }
    let mut buf = Vec::new();
    for (n, arg) in args[idx..].iter().enumerate() {
        if n > 0 {
            buf.push(b' ');
        }
        if escapes {
            escape_bytes(arg, &mut buf);
        } else {
            buf.extend_from_slice(arg.as_bytes());
        }
    }
    if newline {
        buf.push(b'\n');
    }
    emit_fd(sys::STDOUT, &buf);
    0
}

pub fn printf_main(args: &[String]) -> i32 {
    if args.is_empty() {
        err("printf: usage: printf <format> [args]\n");
        return 2;
    }
    print_escaped_format(&args[0], &args[1..]);
    0
}

pub fn pwd_main(_args: &[String]) -> i32 {
    let mut cwd = [0u8; 256];
    let n = sys::getcwd(&mut cwd);
    if n > 0 {
        let s = core::str::from_utf8(&cwd[..n as usize]).unwrap_or("");
        out(s);
        out("\n");
        0
    } else {
        perror_cmd("pwd", None, syscall_errno(n));
        1
    }
}

fn list_one(path: &str, long: bool) -> i32 {
    let fd = sys::open(path.as_bytes(), sys::O_RDONLY | sys::O_DIRECTORY);
    if fd < 0 {
        let code = syscall_errno(fd);
        perror_cmd("ls", Some(path), if code == 0 { 20 } else { code });
        return 2;
    }
    let mut buf = [0u8; 2048];
    loop {
        let n = sys::getdents(fd as usize, &mut buf);
        if n < 0 {
            perror_cmd("ls", Some(path), syscall_errno(n));
            sys::close(fd as usize);
            return 2;
        }
        if n == 0 {
            break;
        }
        let n = n as usize;
        let mut off = 0usize;
        while off + 19 <= n {
            let reclen = u16::from_le_bytes([buf[off + 16], buf[off + 17]]) as usize;
            if reclen < 20 || off + reclen > n {
                break;
            }
            let rec = &buf[off..off + reclen];
            let name_len = rec[19..].iter().position(|&b| b == 0).unwrap_or(rec.len() - 19);
            let name = core::str::from_utf8(&rec[19..19 + name_len]).unwrap_or("?");
            if long {
                out(if rec[18] == sys::DT_DIR { "drwxr-xr-x " } else { "-rw-r--r-- " });
            }
            if rec[18] == sys::DT_DIR && is_tty(sys::STDOUT) {
                out("\x1b[1;34m");
                out(name);
                out("\x1b[0m/");
            } else {
                out(name);
                if rec[18] == sys::DT_DIR {
                    out("/");
                }
            }
            out("\n");
            off += reclen;
        }
    }
    sys::close(fd as usize);
    0
}

pub fn ls_main(args: &[String]) -> i32 {
    let mut long = false;
    let mut paths: Vec<String> = Vec::new();
    for arg in args {
        if arg == "--" {
            continue;
        }
        if arg.starts_with('-') && arg.len() > 1 {
            for ch in arg[1..].chars() {
                if ch == 'l' {
                    long = true;
                }
            }
        } else {
            paths.push(arg.clone());
        }
    }
    if paths.is_empty() {
        paths.push(".".to_string());
    }
    let mut status = 0;
    for path in paths {
        let ret = list_one(&path, long);
        if ret != 0 {
            status = ret;
        }
    }
    status
}

pub fn cat_main(args: &[String]) -> i32 {
    if args.is_empty() {
        let mut buf = [0u8; 512];
        loop {
            let n = sys::read(sys::STDIN, &mut buf);
            if n < 0 {
                perror_cmd("cat", None, syscall_errno(n));
                return 1;
            }
            if n == 0 {
                break;
            }
            emit_fd(sys::STDOUT, &buf[..n as usize]);
        }
        return 0;
    }
    let mut status = 0;
    for path in args {
        if path == "-" {
            let mut buf = [0u8; 512];
            loop {
                let n = sys::read(sys::STDIN, &mut buf);
                if n <= 0 {
                    break;
                }
                emit_fd(sys::STDOUT, &buf[..n as usize]);
            }
            continue;
        }
        let fd = sys::open(path.as_bytes(), sys::O_RDONLY);
        if fd < 0 {
            perror_cmd("cat", Some(path), syscall_errno(fd));
            status = 1;
            continue;
        }
        let mut buf = [0u8; 512];
        loop {
            let n = sys::read(fd as usize, &mut buf);
            if n < 0 {
                perror_cmd("cat", Some(path), syscall_errno(n));
                status = 1;
                break;
            }
            if n == 0 {
                break;
            }
            emit_fd(sys::STDOUT, &buf[..n as usize]);
        }
        sys::close(fd as usize);
    }
    status
}

pub fn touch_main(args: &[String]) -> i32 {
    if args.is_empty() {
        err("usage: touch <file>...\n");
        return 2;
    }
    let mut status = 0;
    for path in args {
        let fd = sys::open(path.as_bytes(), sys::O_WRONLY | sys::O_CREAT | sys::O_APPEND);
        if fd < 0 {
            perror_cmd("touch", Some(path), syscall_errno(fd));
            status = 1;
        } else {
            sys::close(fd as usize);
        }
    }
    status
}

fn make_dir(path: &str, parents: bool) -> i32 {
    if !parents {
        let ret = sys::mkdir(path.as_bytes(), 0o755);
        if ret < 0 {
            perror_cmd("mkdir", Some(path), syscall_errno(ret));
            return 1;
        }
        return 0;
    }
    let parts: Vec<&str> = path.split('/').collect();
    let mut prefix = String::new();
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() {
            if i == 0 {
                prefix.push('/');
            }
            continue;
        }
        if !prefix.is_empty() && !prefix.ends_with('/') {
            prefix.push('/');
        }
        prefix.push_str(part);
        if prefix == "/" {
            continue;
        }
        let ret = sys::mkdir(prefix.as_bytes(), 0o755);
        if ret < 0 {
            let code = syscall_errno(ret);
            if code == 17 && is_dir_path(&prefix) {
                continue;
            }
            perror_cmd("mkdir", Some(prefix.as_str()), code);
            return 1;
        }
    }
    0
}

pub fn mkdir_main(args: &[String]) -> i32 {
    let mut parents = false;
    let mut paths: Vec<String> = Vec::new();
    for arg in args {
        if arg == "--" {
            continue;
        }
        if arg.starts_with('-') && arg.len() > 1 {
            for ch in arg[1..].chars() {
                if ch == 'p' {
                    parents = true;
                }
            }
        } else {
            paths.push(arg.clone());
        }
    }
    if paths.is_empty() {
        err("usage: mkdir [-p] <dir>...\n");
        return 1;
    }
    let mut status = 0;
    for path in paths {
        if make_dir(&path, parents) != 0 {
            status = 1;
        }
    }
    status
}

pub fn rm_main(args: &[String]) -> i32 {
    let mut recursive = false;
    let mut force = false;
    let mut paths: Vec<String> = Vec::new();
    for arg in args {
        if arg == "--" {
            continue;
        }
        if arg.starts_with('-') && arg.len() > 1 {
            for ch in arg[1..].chars() {
                match ch {
                    'r' | 'R' => recursive = true,
                    'f' => force = true,
                    _ => {}
                }
            }
        } else {
            paths.push(arg.clone());
        }
    }
    if paths.is_empty() {
        if force {
            return 0;
        }
        err("usage: rm [-rf] <file>...\n");
        return 1;
    }
    let mut status = 0;
    for path in paths {
        if remove_recursive(&path, recursive, force) != 0 {
            status = 1;
        }
    }
    status
}

pub fn cp_main(args: &[String]) -> i32 {
    let mut recursive = false;
    let mut paths: Vec<String> = Vec::new();
    for arg in args {
        if arg == "--" {
            continue;
        }
        if arg.starts_with('-') && arg.len() > 1 {
            for ch in arg[1..].chars() {
                if ch == 'r' || ch == 'R' || ch == 'a' {
                    recursive = true;
                }
            }
        } else {
            paths.push(arg.clone());
        }
    }
    if paths.len() < 2 {
        err("usage: cp [-r] <src>... <dst>\n");
        return 2;
    }
    let dst_arg = paths.pop().unwrap();
    let dst_is_dir = is_dir_path(&dst_arg);
    if paths.len() > 1 && !dst_is_dir {
        perror_cmd("cp", Some(&dst_arg), 20);
        return 1;
    }
    let mut status = 0;
    for src in paths {
        let dst = if dst_is_dir {
            join_path(&dst_arg, basename(&src))
        } else {
            dst_arg.clone()
        };
        if copy_recursive(&src, &dst, recursive) != 0 {
            status = 1;
        }
    }
    status
}

pub fn mv_main(args: &[String]) -> i32 {
    let mut paths: Vec<String> = Vec::new();
    for arg in args {
        if arg == "--" {
            continue;
        }
        if arg.starts_with('-') && arg.len() > 1 {
            continue;
        }
        paths.push(arg.clone());
    }
    if paths.len() < 2 {
        err("usage: mv <src>... <dst>\n");
        return 2;
    }
    let dst_arg = paths.pop().unwrap();
    let dst_is_dir = is_dir_path(&dst_arg);
    if paths.len() > 1 && !dst_is_dir {
        perror_cmd("mv", Some(&dst_arg), 20);
        return 1;
    }
    let mut status = 0;
    for src in paths {
        let dst = if dst_is_dir {
            join_path(&dst_arg, basename(&src))
        } else {
            dst_arg.clone()
        };
        let ret = sys::rename(src.as_bytes(), dst.as_bytes());
        if ret == 0 {
            continue;
        }
        let src_is_dir = is_dir_path(&src);
        if src_is_dir {
            if copy_recursive(&src, &dst, true) != 0 || remove_recursive(&src, true, false) != 0 {
                status = 1;
            }
        } else if copy_file(&src, &dst) != 0 || remove_recursive(&src, false, false) != 0 {
            status = 1;
        }
    }
    status
}

pub fn env_main(_args: &[String]) -> i32 {
    out("BIN_PATH=/bin\n");
    out("PATH=/bin\n");
    out("HOME=/\n");
    out("USER=root\n");
    out("HOSTNAME=cubeos\n");
    out("SHELL=/bin/csh\n");
    let mut cwd = [0u8; 256];
    let n = sys::getcwd(&mut cwd);
    if n > 0 {
        out("PWD=");
        out(core::str::from_utf8(&cwd[..n as usize]).unwrap_or("/"));
        out("\n");
    }
    0
}

pub fn which_main(args: &[String]) -> i32 {
    if args.is_empty() {
        err("usage: which <command>\n");
        return 2;
    }
    let mut status = 0;
    for name in args {
        if name.contains('/') {
            if stat_path(name).map(|st| (st.st_mode & S_IFMT) != S_IFDIR).unwrap_or(false) {
                out(name);
                out("\n");
            } else {
                perror_cmd("which", Some(name), 2);
                status = 1;
            }
            continue;
        }
        let candidate = join_path("/bin", name);
        if stat_path(&candidate).map(|st| (st.st_mode & S_IFMT) != S_IFDIR).unwrap_or(false) {
            out(&candidate);
            out("\n");
        } else {
            perror_cmd("which", Some(name), 2);
            status = 1;
        }
    }
    status
}

pub fn sqrt_main(args: &[String]) -> i32 {
    let Some(arg) = args.first() else {
        err("usage: sqrt <n>\n");
        return 2;
    };
    let value: f64 = arg.parse().unwrap_or(0.0);
    print_f64(qlibc::libm::sqrt(value));
    out("\n");
    0
}

pub fn clear_main(_args: &[String]) -> i32 {
    out("\x1b[2J\x1b[H");
    0
}

pub fn sleep_main(args: &[String]) -> i32 {
    let secs = args.first().and_then(|a| a.parse::<i64>().ok()).unwrap_or(0);
    if secs < 0 {
        err("sleep: invalid time interval\n");
        return 1;
    }
    let req = sys::TimeSpec { tv_sec: secs, tv_nsec: 0 };
    sys::nanosleep(&req, None);
    0
}

pub fn version_main(_args: &[String]) -> i32 {
    out("\nCTK shell - CubeOS terminal shell.\n");
    out("version 0.1.0-0010-alpha release (x86_64-cubeos-ctk)\n");
    out("This program from CTK(CubeToolKit) free-software pack.\n");
    out("Copyright (C) 2026 CubeDev team\n");
    out("License GPLv3+: GNU GPL version 3 or later\n");
    out("http://gnu.org/licenses/gpl.html\n");
    out("\n");
    out("You are free to change and redistribute it.\n");
    out("There is NO WARRANTY, to the extent permitted by law.\n");
    0
}

fn cat_plain(path: &str) {
    if let Ok(text) = read_file_string(path) {
        out(text.trim_end());
        out("\n");
    }
}

pub fn cubefetch_main(_args: &[String]) -> i32 {
    out("\n");
    out("  ______________________    \n");
    out(" /                     /|    root@cubeos\n");
    out("/_____________________/ |   -----------------------\n");
    out("|                     | |   OS: ");
    cat_plain("/system/info/os-release");
    out("|::::       ::        | |   Host: ");
    cat_plain("/system/info/comp");
    out("|::         ::   .... | |   Kernel: ");
    cat_plain("/system/info/kernel-release");
    out("|::   :: :: :::: :''' | |   Uptime: ");
    cat_plain("/system/info/uptime");
    out("|:::: ::::: :::: .... | |   Shell: ");
    out("csh v0.1.0-0010-alpha release\n");
    out("|     ..... ....      | |   Display: ");
    cat_plain("/system/info/display");
    out("|     :   : :...      | |   DE: ");
    cat_plain("/system/info/desk-env");
    out("|     :...: ...:      | /   WM: ");
    cat_plain("/system/info/win-man");
    out("|_____________________|/    WM Theme: ");
    cat_plain("/system/info/wm-theme");
    out("                            Theme: ");
    cat_plain("/system/info/de-theme");
    out("                            Icons: ");
    cat_plain("/system/info/icons");
    out("                            Font: ");
    cat_plain("/system/info/font");
    out("                            Cursor: ");
    cat_plain("/system/info/cursor");
    out("                            Terminal: ");
    cat_plain("/system/info/term");
    out("                            Terminal Font: ");
    cat_plain("/system/info/term-font");
    out("                            CPU: ");
    cat_plain("/system/info/cpu-m");
    out("                            GPU: \n");
    0
}
