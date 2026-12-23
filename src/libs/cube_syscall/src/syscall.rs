use core::arch::asm;
use crate::consts::*;

#[inline]
pub fn syscall0(a: usize) -> usize {
    unsafe {
        let mut ret = a;
        asm!("syscall", inout("rax") ret, out("rcx") _, out("r11") _, options(nostack));
        ret
    }
}

#[inline]
pub fn syscall1(a: usize, b: usize) -> usize {
    unsafe {
        let mut ret = a;
        asm!("syscall", inout("rax") ret, in("rdi") b, out("rcx") _, out("r11") _, options(nostack));
        ret
    }
}

#[inline]
pub fn syscall2(a: usize, b: usize, c: usize) -> usize {
    unsafe {
        let mut ret = a;
        asm!("syscall", inout("rax") ret, in("rdi") b, in("rsi") c, out("rcx") _, out("r11") _, options(nostack));
        ret
    }
}

#[inline]
pub fn syscall3(a: usize, b: usize, c: usize, d: usize) -> usize {
    unsafe {
        let mut ret = a;
        asm!("syscall", inout("rax") ret, in("rdi") b, in("rsi") c, in("rdx") d, out("rcx") _, out("r11") _, options(nostack));
        ret
    }
}

#[inline]
pub fn syscall4(a: usize, b: usize, c: usize, d: usize, e: usize) -> usize {
    unsafe {
        let mut ret = a;
        asm!("syscall", inout("rax") ret, in("rdi") b, in("rsi") c, in("rdx") d, in("r10") e, out("rcx") _, out("r11") _, options(nostack));
        ret
    }
}

#[inline]
pub fn syscall5(a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    unsafe {
        let mut ret = a;
        asm!("syscall", inout("rax") ret, in("rdi") b, in("rsi") c, in("rdx") d, in("r10") e, in("r8") f, out("rcx") _, out("r11") _, options(nostack));
        ret
    }
}

#[inline]
pub fn syscall6(a: usize, b: usize, c: usize, d: usize, e: usize, f: usize, g: usize) -> usize {
    unsafe {
        let mut ret = a;
        asm!("syscall", inout("rax") ret, in("rdi") b, in("rsi") c, in("rdx") d, in("r10") e, in("r8") f, in("r9") g, out("rcx") _, out("r11") _, options(nostack));
        ret
    }
}

// === Удобные обёртки ===

pub fn write(fd: usize, buf: &[u8]) -> isize {
    syscall3(SYS_WRITE, fd, buf.as_ptr() as usize, buf.len()) as isize
}

pub fn read(fd: usize, buf: &mut [u8]) -> isize {
    syscall3(SYS_READ, fd, buf.as_mut_ptr() as usize, buf.len()) as isize
}

pub fn exit(code: usize) -> ! {
    syscall1(SYS_EXIT, code);
    loop {}
}

pub fn debug(msg: &str) -> isize {
    syscall3(SYS_DEBUG, msg.as_ptr() as usize, msg.len(), 0) as isize
}

pub fn open(path: &[u8], flags: usize) -> isize {
    syscall3(SYS_OPEN, flags, path.as_ptr() as usize, path.len()) as isize
}

pub fn close(fd: usize) -> isize {
    syscall1(SYS_CLOSE, fd) as isize
}

pub fn getdents(fd: usize, buf: &mut [u8]) -> isize {
    syscall3(SYS_GETDENTS, fd, buf.as_mut_ptr() as usize, buf.len()) as isize
}

pub fn chdir(path: &[u8]) -> isize {
    syscall2(SYS_CHDIR, path.as_ptr() as usize, path.len()) as isize
}

pub fn getcwd(buf: &mut [u8]) -> isize {
    syscall2(SYS_GETCWD, buf.as_mut_ptr() as usize, buf.len()) as isize
}

pub fn mkdir(path: &[u8], mode: usize) -> isize {
    syscall3(SYS_MKDIR, path.as_ptr() as usize, path.len(), mode) as isize
}

pub fn unlink(path: &[u8]) -> isize {
    syscall2(SYS_UNLINK, path.as_ptr() as usize, path.len()) as isize
}

pub fn rmdir(path: &[u8]) -> isize {
    syscall2(SYS_RMDIR, path.as_ptr() as usize, path.len()) as isize
}

/// Структура метаданных файла для stat/fstat
/// Редактировал: CubeDev
#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct KernelStat {
    pub st_dev:     u64,
    pub st_ino:     u64,
    pub st_mode:    u32,
    pub st_nlink:   u32,
    pub st_uid:     u32,
    pub st_gid:     u32,
    pub st_rdev:    u64,
    pub st_size:    u64,
    pub st_blksize: u64,
    pub st_blocks:  u64,
    pub st_atime:   i64,
    pub st_mtime:   i64,
    pub st_ctime:   i64,
}

/// Структура времени для clock_gettime и nanosleep
/// Редактировал: CubeDev
#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct TimeSpec {
    pub tv_sec:  i64,
    pub tv_nsec: i64,
}


pub fn lseek(fd: usize, offset: isize, whence: usize) -> isize {
    syscall3(SYS_LSEEK, fd, offset as usize, whence) as isize
}


pub fn brk(addr: usize) -> usize {
    syscall1(SYS_BRK, addr)
}


pub fn mmap(addr: usize, len: usize, prot: usize, flags: usize, fd: isize) -> isize {
    syscall5(SYS_MMAP, addr, len, prot, flags, fd as usize) as isize
}


pub fn munmap(addr: usize, len: usize) -> isize {
    syscall2(SYS_MUNMAP, addr, len) as isize
}


pub fn fstat(fd: usize, st: &mut KernelStat) -> isize {
    syscall2(SYS_FSTAT, fd, st as *mut KernelStat as usize) as isize
}


pub fn stat(path: &[u8], st: &mut KernelStat) -> isize {
    syscall3(SYS_STAT, path.as_ptr() as usize, path.len(), st as *mut KernelStat as usize) as isize
}


pub fn fcntl(fd: usize, cmd: usize, arg: usize) -> isize {
    syscall3(SYS_FCNTL, fd, cmd, arg) as isize
}


pub fn getpid() -> isize {
    syscall0(SYS_GETPID) as isize
}


pub fn clock_gettime(clock_id: usize, tp: &mut TimeSpec) -> isize {
    syscall2(SYS_CLOCK_GETTIME, clock_id, tp as *mut TimeSpec as usize) as isize
}


pub fn nanosleep(req: &TimeSpec, rem: Option<&mut TimeSpec>) -> isize {
    let rem_ptr = match rem {
        Some(r) => r as *mut TimeSpec as usize,
        None => 0,
    };
    syscall2(SYS_NANOSLEEP, req as *const TimeSpec as usize, rem_ptr) as isize
}


pub fn pipe(fds: &mut [i32; 2]) -> isize {
    syscall1(SYS_PIPE, fds.as_mut_ptr() as usize) as isize
}


pub fn dup(oldfd: usize) -> isize {
    syscall1(SYS_DUP, oldfd) as isize
}


pub fn dup2(oldfd: usize, newfd: usize) -> isize {
    syscall2(SYS_DUP2, oldfd, newfd) as isize
}


pub fn getppid() -> isize {
    syscall0(SYS_GETPPID) as isize
}


pub fn fork() -> isize {
    syscall0(SYS_FORK) as isize
}


pub fn clone(entry: usize, stack_top: usize) -> isize {
    syscall2(SYS_CLONE, entry, stack_top) as isize
}


pub fn execve(path: &[u8]) -> isize {
    syscall2(SYS_EXECVE, path.as_ptr() as usize, path.len()) as isize
}

/// Заменяет текущий процесс с передачей argv (массив указателей, завершённый NULL)
pub fn execve_argv(path: &[u8], argv: *const *const u8) -> isize {
    syscall3(SYS_EXECVE, path.as_ptr() as usize, path.len(), argv as usize) as isize
}


pub fn waitpid(pid: isize, status: Option<&mut i32>, options: usize) -> isize {
    let status_ptr = match status {
        Some(s) => s as *mut i32 as usize,
        None => 0,
    };
    syscall3(SYS_WAIT4, pid as usize, status_ptr, options) as isize
}


pub fn futex(uaddr: *const u32, op: usize, val: u32) -> isize {
    syscall3(SYS_FUTEX, uaddr as usize, op, val as usize) as isize
}


pub fn kill(pid: usize, sig: u32) -> isize {
    syscall2(SYS_KILL, pid, sig as usize) as isize
}


pub fn sigaction(sig: u32, handler: usize) -> isize {
    syscall2(SYS_SIGACTION, sig as usize, handler) as isize
}


pub fn sigprocmask(how: usize, set: Option<&u64>, oldset: Option<&mut u64>) -> isize {
    let set_ptr = match set {
        Some(s) => s as *const u64 as usize,
        None => 0,
    };
    let old_ptr = match oldset {
        Some(o) => o as *mut u64 as usize,
        None => 0,
    };
    syscall3(SYS_SIGPROCMASK, how, set_ptr, old_ptr) as isize
}

// The kernel takes both paths in one buffer, "old\0new", so the call stays within three arguments.
pub fn rename(old: &[u8], new: &[u8]) -> isize {
    let mut buf = [0u8; 512];
    if old.len() + 1 + new.len() > buf.len() {
        return -1;
    }
    buf[..old.len()].copy_from_slice(old);
    buf[old.len() + 1..old.len() + 1 + new.len()].copy_from_slice(new);
    let total = old.len() + 1 + new.len();
    syscall2(SYS_RENAME, buf.as_ptr() as usize, total) as isize
}

pub fn load_driver(path: &[u8]) -> isize {
    syscall2(SYS_LOAD_DRIVER, path.as_ptr() as usize, path.len()) as isize
}

pub fn driver_count() -> usize {
    syscall0(SYS_DRIVER_COUNT)
}

pub fn driver_info(index: usize, info: &mut DriverInfo) -> isize {
    syscall3(
        SYS_DRIVER_INFO,
        index,
        info as *mut DriverInfo as usize,
        core::mem::size_of::<DriverInfo>(),
    ) as isize
}

/// Packs NUL-separated arguments and starts a new user task.
pub fn exec(args: &[&[u8]]) -> isize {
    let mut buf = [0u8; 512];
    let mut pos = 0;
    for arg in args {
        if pos + arg.len() + 1 > buf.len() {
            return -7;
        }
        buf[pos..pos + arg.len()].copy_from_slice(arg);
        pos += arg.len();
        buf[pos] = 0;
        pos += 1;
    }
    syscall2(SYS_EXEC, buf.as_ptr() as usize, pos) as isize
}
