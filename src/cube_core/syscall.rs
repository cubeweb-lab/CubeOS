// src/cube_core/syscall.rs
use core::arch::asm;
use crate::fs::{self, DirItem, FSManager, EMPTY_ITEM};

const IA32_EFER:  u32 = 0xC0000080;
const IA32_STAR:  u32 = 0xC0000081;
const IA32_LSTAR: u32 = 0xC0000082;
const IA32_FMASK: u32 = 0xC0000084;

// Номера syscall (должны совпадать с cube_syscall)
pub const SYS_READ:     u64 = 0;
pub const SYS_WRITE:    u64 = 1;
pub const SYS_OPEN:     u64 = 2;
pub const SYS_CLOSE:    u64 = 3;
pub const SYS_EXIT:     u64 = 5;
pub const SYS_LSEEK:    u64 = 8;
pub const SYS_MMAP:     u64 = 9;
pub const SYS_MUNMAP:   u64 = 10;
pub const SYS_GETDENTS: u64 = 11;
pub const SYS_GETCWD:   u64 = 12;
pub const SYS_CHDIR:    u64 = 13;
pub const SYS_MKDIR:    u64 = 14;
pub const SYS_BRK:      u64 = 15;
pub const SYS_FCNTL:    u64 = 16;
pub const SYS_STAT:     u64 = 17;
pub const SYS_SIGACTION:   u64 = 18;
pub const SYS_SIGPROCMASK: u64 = 19;
pub const SYS_PIPE:        u64 = 22;
pub const SYS_DUP:         u64 = 32;
pub const SYS_DUP2:        u64 = 33;
pub const SYS_UNLINK:      u64 = 34;
pub const SYS_NANOSLEEP:   u64 = 35;
pub const SYS_GETPID:      u64 = 39;
pub const SYS_FSTAT:       u64 = 50;
pub const SYS_CLONE:       u64 = 56;
pub const SYS_FORK:        u64 = 57;
pub const SYS_EXECVE:      u64 = 59;
pub const SYS_WAIT4:       u64 = 61;
pub const SYS_KILL:        u64 = 62;
pub const SYS_DEBUG:         u64 = 78;
pub const SYS_RENAME:        u64 = 82;
pub const SYS_EXEC:          u64 = 99;
pub const SYS_FB_INFO:       u64 = 100;
pub const SYS_FB_MAP:        u64 = 101;
pub const SYS_LOAD_DRIVER:   u64 = 102;
pub const SYS_DRIVER_COUNT:  u64 = 103;
pub const SYS_DRIVER_INFO:   u64 = 104;
pub const SYS_GETPPID:       u64 = 110;
pub const SYS_FUTEX:         u64 = 202;
pub const SYS_CLOCK_GETTIME: u64 = 228;

// Коды ошибок POSIX (возвращаются со знаком минус)
// Редактировал: CubeDev
const EPERM:  i64 = 1;
const ENOENT: i64 = 2;
const ESRCH:  i64 = 3;
const EINTR:  i64 = 4;
const EIO:    i64 = 5;
const EBADF:  i64 = 9;
const ECHILD: i64 = 10;
const EAGAIN: i64 = 11;
const ENOMEM: i64 = 12;
const EFAULT: i64 = 14;
const EINVAL: i64 = 22;
const EMFILE: i64 = 24;
const ESPIPE: i64 = 29;
const EPIPE:  i64 = 32;
const ENOSYS: i64 = 38;

// Константы для lseek, mmap, fcntl и stat
// Редактировал: CubeDev
const SEEK_SET: u64 = 0;
const SEEK_CUR: u64 = 1;
const SEEK_END: u64 = 2;

const PROT_WRITE: u64 = 0x2;
const MAP_FIXED:  u64 = 0x10;
const MAP_ANON:   u64 = 0x20;

const F_DUPFD: u64 = 0;
const F_GETFD: u64 = 1;
const F_SETFD: u64 = 2;
const F_GETFL: u64 = 3;
const F_SETFL: u64 = 4;

const S_IFCHR: u32 = 0o020000;
const S_IFDIR: u32 = 0o040000;
const S_IFREG: u32 = 0o100000;

/// Структура метаданных файла для stat/fstat (совместима с libc)
/// Редактировал: CubeDev
#[repr(C)]
#[derive(Copy, Clone)]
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
#[derive(Copy, Clone)]
pub struct TimeSpec {
    pub tv_sec:  i64,
    pub tv_nsec: i64,
}

#[inline]
fn err(code: i64) -> u64 {
    (-code) as u64
}

// open() flags
const O_WRONLY:    u64 = 0o1;
const O_RDWR:      u64 = 0o2;
const O_CREAT:     u64 = 0o100;
const O_TRUNC:     u64 = 0o1000;
const O_APPEND:    u64 = 0o2000;
const O_DIRECTORY: u64 = 0o200000;

// file types
const DT_REG: u8 = 8;
const DT_DIR: u8 = 4;

static mut KERNEL_RSP: u64 = 0;
static mut USER_RSP:   u64 = 0;
static mut USER_RIP:   u64 = 0;

// Указатели кучи (brk) и анонимного mmap текущего процесса
// Редактировал: CubeDev
static mut BRK_CUR:   u64 = crate::vmm::USER_HEAP_START;
static mut MMAP_NEXT: u64 = crate::vmm::USER_MMAP_BASE;

/// Сбрасывает состояние пользовательской кучи и mmap перед запуском нового процесса
/// Редактировал: CubeDev
pub fn reset_process_memory() {
    unsafe {
        BRK_CUR = crate::vmm::USER_HEAP_START;
        MMAP_NEXT = crate::vmm::USER_MMAP_BASE;
    }
}

// Таблица fd
const MAX_FD: usize = 16;
const MAX_PATH: usize = 256;
const MAX_DIR_ITEMS: usize = 64;

// The kernel stack of a user task is a single 4 KiB page, far too small for this array (~18 KiB),
// so it lives in static memory. Only getdents uses it, and the kernel runs one syscall at a time here.
static mut DIR_ITEMS: [DirItem; MAX_DIR_ITEMS] = [EMPTY_ITEM; MAX_DIR_ITEMS];

// Files open for writing are edited in memory and written back on close. Each fd owns one buffer.
const WRITE_LIMIT: usize = 4096;
static mut WRITE_BUF: [[u8; WRITE_LIMIT]; MAX_FD] = [[0; WRITE_LIMIT]; MAX_FD];

#[derive(Copy, Clone)]
enum FdKind {
    Free,
    // Путь абсолютный, нормализованный через Zig
    File { path: [u8; MAX_PATH], path_len: usize, size: u32, offset: u32 },
    // pos — индекс следующей записи, которую вернёт getdents
    Dir  { path: [u8; MAX_PATH], path_len: usize, pos: usize },
    // size — длина буфера, pos — текущая позиция записи
    Write { path: [u8; MAX_PATH], path_len: usize, size: usize, pos: usize },
    PipeRead(usize),
    PipeWrite(usize),
}

// Кольцевые буферы для POSIX-пайпов
// Редактировал: CubeDev
const MAX_PIPES: usize = 8;
const PIPE_BUF_SIZE: usize = 1024;

#[derive(Copy, Clone)]
struct PipeSlot {
    active: bool,
    buf: [u8; PIPE_BUF_SIZE],
    head: usize,
    tail: usize,
    len: usize,
    readers: usize,
    writers: usize,
}

impl PipeSlot {
    const fn empty() -> Self {
        Self {
            active: false,
            buf: [0; PIPE_BUF_SIZE],
            head: 0,
            tail: 0,
            len: 0,
            readers: 0,
            writers: 0,
        }
    }
}

static mut PIPES: [PipeSlot; MAX_PIPES] = [PipeSlot::empty(); MAX_PIPES];

#[derive(Copy, Clone)]
struct Fd { kind: FdKind }

// FIXME: FDS, CWD_*, and WRITE_BUF are global, so user tasks share descriptors
// and working directories. Move this state into the task/address-space object
// before supporting concurrent interactive jobs.
static mut FDS: [Fd; MAX_FD] = [Fd { kind: FdKind::Free }; MAX_FD];

// Текущая директория: кластер (0 = корень) и абсолютный путь
static mut CWD_CLUSTER: u32 = 0;
static mut CWD_PATH:    [u8; MAX_PATH] = {
    let mut path = [0u8; MAX_PATH];
    path[0] = b'/';
    path
};
static mut CWD_PATH_LEN: usize = 1;

unsafe fn wrmsr(msr: u32, val: u64) {
    let lo = val as u32;
    let hi = (val >> 32) as u32;
    asm!("wrmsr", in("ecx") msr, in("eax") lo, in("edx") hi);
}

unsafe fn rdmsr(msr: u32) -> u64 {
    let lo: u32;
    let hi: u32;
    asm!("rdmsr", in("ecx") msr, out("eax") lo, out("edx") hi);
    ((hi as u64) << 32) | lo as u64
}

/// Stack the syscall entry switches to. The scheduler updates it on every switch to a user task.
pub fn set_kernel_rsp(kernel_rsp: u64) {
    unsafe { KERNEL_RSP = kernel_rsp };
}

pub fn init_syscall(kernel_rsp: u64) {
    unsafe {
        KERNEL_RSP = kernel_rsp;

        let efer = rdmsr(IA32_EFER);
        wrmsr(IA32_EFER, efer | 1);

        // syscall loads CS = STAR[47:32] (kernel code 0x08) and SS = that + 8 (kernel data 0x10).
        // Using the user-code selector 0x18 here made every interrupt taken inside a syscall push CS=0x18,
        // and the iretq that returned from it raised #GP.
        wrmsr(IA32_STAR, (0x10u64 << 48) | (0x08u64 << 32));
        wrmsr(IA32_LSTAR, syscall_entry as u64);
        // Mask TF, IF and DF on entry. IF must be clear until the entry stub has
        // switched to the kernel stack, or an IRQ taken between `syscall` and the
        // RSP swap pushes its frame onto the user stack (kernel then runs on it).
        // Blocking stdin reads re-enable interrupts explicitly once safe.
        wrmsr(IA32_FMASK, 0x700);

        crate::serial::send_string("[SYSCALL] syscall/sysret configured\n");
        crate::serial::send_string("[TSS] rsp0=");
        print_u64(kernel_rsp);
        crate::serial::send_string("\n");
    }
}

#[unsafe(naked)]
unsafe extern "C" fn syscall_entry() {
    core::arch::naked_asm!(
        // сохранить user RSP/RIP и положить user RSP на стек ядра
        "mov [rip + {user_rsp}], rsp",
        "mov [rip + {user_rip}], rcx",
        "mov r10, rsp",
        "mov rsp, [rip + {kernel_rsp}]",
        "push r10",

        // user RIP/RFLAGS → на стек (для iretq)
        "push rcx",
        "push r11",

        // сохранить аргументы и caller-saved
        "push rdi", "push rsi", "push rdx",
        "push r8", "push r9", "push r10",

        // kernel DS/ES
        "push rax",
        "mov ax, 0x10",
        "mov ds, ax",
        "mov es, ax",
        "pop rax",

        // System V: (num=rdi, a1=rsi, a2=rdx, a3=rcx, a4=r8, a5=r9)
        // Редактировал: CubeDev
        "mov r9, r8",
        "mov r8, r10",
        "mov rcx, rdx",
        "mov rdx, rsi",
        "mov rsi, rdi",
        "mov rdi, rax",
        "call {handler}",

        // восстановить user DS/ES
        "push rax",
        "mov ax, 0x23",
        "mov ds, ax",
        "mov es, ax",
        "pop rax",

        // восстановить регистры
        "pop r10", "pop r9", "pop r8",
        "pop rdx", "pop rsi", "pop rdi",
        "pop r11",   // user RFLAGS
        "pop rcx",   // user RIP
        "pop r10",   // user RSP

        // iretq-фрейм: SS, RSP, RFLAGS, CS, RIP
        "push 0x23",
        "push r10",
        "push r11",
        "push 0x1B",
        "push rcx",
        "iretq",

        user_rsp   = sym USER_RSP,
        user_rip   = sym USER_RIP,
        kernel_rsp = sym KERNEL_RSP,
        handler    = sym syscall_dispatch,
    );
}

// === Вспомогательные ===

// Проверка, что указатель находится в пользовательском пространстве (canonical user addresses)
// Для x86_64 canonical user addresses: 0x0000_7FFF_FFFF_FFFF и ниже
fn is_user_address(ptr: u64) -> bool {
    ptr <= 0x00007FFFFFFFFFFF
}

// Пользовательский буфер [ptr, ptr+len) целиком лежит в user-пространстве
fn user_range_ok(ptr: u64, len: usize) -> bool {
    len > 0 && ptr != 0 && is_user_address(ptr) && is_user_address(ptr + len as u64 - 1)
}

unsafe fn copy_user_str(ptr: u64, len: u64, out: &mut [u8]) -> Option<usize> {
    if ptr == 0 || len == 0 || len as usize > out.len() {
        return None;
    }
    // Защита от обращения к памяти ядра из Ring 3
    if !user_range_ok(ptr, len as usize) {
        return None;
    }
    let src = ptr as *const u8;
    for i in 0..len as usize {
        out[i] = *src.add(i);
    }
    Some(len as usize)
}

unsafe fn fd_alloc() -> Option<usize> {
    for i in 3..MAX_FD {
        if let FdKind::Free = FDS[i].kind {
            return Some(i);
        }
    }
    None
}

fn print_u64(mut n: u64) {
    let mut b = [0u8; 20];
    let mut i = 20;
    if n == 0 { i -= 1; b[i] = b'0'; }
    else { while n > 0 { i -= 1; b[i] = (n % 10) as u8 + b'0'; n /= 10; } }
    crate::serial::send_string(core::str::from_utf8(&b[i..]).unwrap_or("?"));
}

fn scancode_to_ascii(sc: u8) -> Option<u8> {
    if sc & 0x80 != 0 { return None; }
    const MAP: [u8; 0x3A] = [
        0, 0, b'1', b'2', b'3', b'4', b'5', b'6', b'7', b'8', b'9', b'0',
        b'-', b'=', 0, 0,
        b'q', b'w', b'e', b'r', b't', b'y', b'u', b'i', b'o', b'p',
        b'[', b']', b'\n', 0,
        b'a', b's', b'd', b'f', b'g', b'h', b'j', b'k', b'l',
        b';', b'\'', b'`', 0,
        b'\\', b'z', b'x', b'c', b'v', b'b', b'n', b'm',
        b',', b'.', b'/', 0,
        b'*', 0, b' ',
    ];
    if (sc as usize) < MAP.len() {
        let c = MAP[sc as usize];
        if c != 0 { Some(c) } else { None }
    } else { None }
}

// Копия текущего рабочего каталога (кластер и путь) для разрешения относительных путей
unsafe fn cwd_snapshot() -> (u32, [u8; MAX_PATH], usize) {
    (CWD_CLUSTER, CWD_PATH, CWD_PATH_LEN)
}

// Opens a file for writing. O_CREAT creates it when missing; without O_TRUNC the existing contents are kept.
unsafe fn open_for_write(flags: u64, input: &[u8]) -> u64 {
    let (cwd_cluster, cwd_path, cwd_len) = cwd_snapshot();
    if fs::resolve(cwd_cluster, &cwd_path[..cwd_len], input).is_none() {
        if flags & O_CREAT == 0 { return u64::MAX; }
        if !fs::write_file(cwd_cluster, input, &[]) { return u64::MAX; }
    }
    let resolved = match fs::resolve(cwd_cluster, &cwd_path[..cwd_len], input) {
        Some(r) => r,
        None => return u64::MAX,
    };
    let abs_len = resolved.path_len as usize;
    let stat = match fs::stat(0, &resolved.path[..abs_len]) {
        Some(s) => s,
        None => return u64::MAX,
    };
    if stat.is_dir != 0 || stat.size as usize > WRITE_LIMIT { return u64::MAX; }
    let fd = match fd_alloc() {
        Some(fd) => fd,
        None => return u64::MAX,
    };

    let mut size = 0usize;
    if flags & O_TRUNC == 0 && stat.size > 0 {
        let write_bufs = &mut *core::ptr::addr_of_mut!(WRITE_BUF);
        let buf = &mut write_bufs[fd][..stat.size as usize];
        match fs::read(0, &resolved.path[..abs_len], 0, buf) {
            Some(n) => size = n,
            None => return u64::MAX,
        }
    }
    let pos = if flags & O_APPEND != 0 { size } else { 0 };
    FDS[fd].kind = FdKind::Write { path: resolved.path, path_len: abs_len, size, pos };
    fd as u64
}

// Copies user bytes into the fd's buffer at its position and advances the position.
unsafe fn write_file_fd(fd: usize, ptr: u64, len: u64) -> u64 {
    if fd >= MAX_FD || len == 0 || !user_range_ok(ptr, len as usize) { return u64::MAX; }
    let (pos, size) = match FDS[fd].kind {
        FdKind::Write { pos, size, .. } => (pos, size),
        _ => return u64::MAX,
    };
    let n = len as usize;
    if pos + n > WRITE_LIMIT { return u64::MAX; }
    let src = core::slice::from_raw_parts(ptr as *const u8, n);
    let write_bufs = &mut *core::ptr::addr_of_mut!(WRITE_BUF);
    write_bufs[fd][pos..pos + n].copy_from_slice(src);
    let new_pos = pos + n;
    if let FdKind::Write { ref mut pos, ref mut size, .. } = FDS[fd].kind {
        *pos = new_pos;
        *size = (*size).max(new_pos);
    }
    n as u64
}

// Writes the buffer of a file opened for writing back to the volume. Other fds have nothing to flush.
unsafe fn flush_write_fd(fd: usize) -> u64 {
    let (path, path_len, size) = match FDS[fd].kind {
        FdKind::Write { path, path_len, size, .. } => (path, path_len, size),
        _ => return 0,
    };
    let write_bufs = &*core::ptr::addr_of!(WRITE_BUF);
    let data = &write_bufs[fd][..size];
    if fs::write_file(0, &path[..path_len], data) { 0 } else { u64::MAX }
}

// Shift state from the make/break codes of the two shift keys.
static mut SHIFT_DOWN: bool = false;

// Like scancode_to_ascii, but tracks Shift so capital letters and symbols such as '>' come out right.
fn key_to_ascii(sc: u8) -> Option<u8> {
    match sc {
        0x2A | 0x36 => {
            unsafe { SHIFT_DOWN = true };
            return None;
        }
        0xAA | 0xB6 => {
            unsafe { SHIFT_DOWN = false };
            return None;
        }
        _ => {}
    }
    let c = scancode_to_ascii(sc)?;
    if unsafe { SHIFT_DOWN } { Some(shifted(c)) } else { Some(c) }
}

fn shifted(c: u8) -> u8 {
    match c {
        b'a'..=b'z' => c - 32,
        b'1' => b'!', b'2' => b'@', b'3' => b'#', b'4' => b'$', b'5' => b'%',
        b'6' => b'^', b'7' => b'&', b'8' => b'*', b'9' => b'(', b'0' => b')',
        b'-' => b'_', b'=' => b'+', b'[' => b'{', b']' => b'}', b'\\' => b'|',
        b';' => b':', b'\'' => b'"', b'`' => b'~', b',' => b'<', b'.' => b'>', b'/' => b'?',
        _ => c,
    }
}

// === Главный dispatcher ===

#[no_mangle]
/*extern "C" fn syscall_dispatch(num: u64, a1: u64, a2: u64, a3: u64) -> u64 {*/
// Закомментировал: CubeDev
extern "C" fn syscall_dispatch(num: u64, a1: u64, a2: u64, a3: u64, a4: u64, _a5: u64) -> u64 {
    match num {
        SYS_WRITE => {
            if a1 >= 3 {
                return unsafe { write_file_fd(a1 as usize, a2, a3) };
            }
            if a1 <= 2 && a2 != 0 && a3 > 0 && a3 <= 0x10000 {
                // FIXME: validate a2/a3 with user_range_ok first; otherwise a
                // bad pointer can make the kernel read and echo kernel memory.
                let ptr = a2 as *const u8;
                for i in 0..a3 as usize {
                    let byte = unsafe { *ptr.add(i) };
                    crate::serial::send_byte(byte);
                    crate::vesa_log::console_putc(byte);
                }
                a3
            } else if (a1 as usize) < MAX_FD && a2 != 0 && a3 > 0 {
                // Запись в открытый пайп
                // Редактировал: CubeDev
                let fd = a1 as usize;
                unsafe {
                    if let FdKind::PipeWrite(pid) = FDS[fd].kind {
                        let p = &mut PIPES[pid];
                        if p.readers == 0 {
                            return err(EPIPE);
                        }
                        let src = a2 as *const u8;
                        let max = (a3 as usize).min(PIPE_BUF_SIZE - p.len);
                        for i in 0..max {
                            p.buf[p.tail] = *src.add(i);
                            p.tail = (p.tail + 1) % PIPE_BUF_SIZE;
                            p.len += 1;
                        }
                        max as u64
                    } else {
                        err(EBADF)
                    }
                }
            } else { 0 }
        }
        SYS_READ => {
            let fd = a1 as usize;
            if a2 == 0 || a3 == 0 { return u64::MAX; }

            // stdin — клавиатура PS/2 и последовательный порт COM1
            // Редактировал: CubeDev
            if fd == 0 {
                // FIXME: validate a2/a3 with user_range_ok before writing
                // keyboard bytes; this path currently trusts the destination.
                let buf = a2 as *mut u8;
                let max = a3 as usize;
                let mut n = 0usize;
                while n < max {
                    let next_ch = if let Some(sc) = crate::interrupts::keyboard_pop() {
                        key_to_ascii(sc)
                    } else if let Some(raw) = crate::serial::try_read_byte() {
                        Some(if raw == b'\r' { b'\n' } else { raw })
                    } else {
                        None
                    };

                    if let Some(ch) = next_ch {
                        unsafe {
                            *buf.add(n) = ch;
                            crate::serial::send_byte(ch);
                        }
                        crate::vesa_log::console_putc(ch);
                        n += 1;
                        if ch == b'\n' { break; }
                    } else if n == 0 {
                        unsafe { core::arch::asm!("sti", "hlt", "cli") };
                    } else {
                        break;
                    }
                }
                return n as u64;
            }

            // Чтение из файлов
            if fd >= MAX_FD { return u64::MAX; }
            if !user_range_ok(a2, a3 as usize) { return u64::MAX; }

            unsafe {
                match FDS[fd].kind {
                    FdKind::File { path, path_len, size, offset } => {
                        let remaining = size.saturating_sub(offset) as usize;
                        let to_read = (a3 as usize).min(remaining);
                        if to_read == 0 { return 0; }
                        let out = core::slice::from_raw_parts_mut(a2 as *mut u8, to_read);
                        match fs::read(0, &path[..path_len], offset, out) {
                            Some(n) => {
                                if let FdKind::File { ref mut offset, .. } = FDS[fd].kind {
                                    *offset += n as u32;
                                }
                                n as u64
                            }
                            None => u64::MAX,
                        }
                    }
                    FdKind::Dir { .. } => 0,
                    // Чтение из открытого пайпа
                    // Редактировал: CubeDev
                    FdKind::PipeRead(pid) => {
                        let p = &mut PIPES[pid];
                        if p.len == 0 {
                            return 0;
                        }
                        let dst = a2 as *mut u8;
                        let to_read = (a3 as usize).min(p.len);
                        for i in 0..to_read {
                            *dst.add(i) = p.buf[p.head];
                            p.head = (p.head + 1) % PIPE_BUF_SIZE;
                            p.len -= 1;
                        }
                        to_read as u64
                    }
                    FdKind::PipeWrite(_) => err(EBADF),
                    FdKind::Write { .. } => u64::MAX,
                    FdKind::Free => err(EBADF),
                }
            }
        }
        SYS_OPEN => {
            // a1 = flags, a2 = path_ptr, a3 = path_len
            if a2 == 0 || a3 == 0 { return u64::MAX; }
            let mut pathbuf = [0u8; MAX_PATH];
            let pathlen = match unsafe { copy_user_str(a2, a3, &mut pathbuf) } {
                Some(n) => n, None => return u64::MAX,
            };
            if a1 & (O_WRONLY | O_RDWR) != 0 {
                return unsafe { open_for_write(a1, &pathbuf[..pathlen]) };
            }
            unsafe {
                let (cwd_cluster, cwd_path, cwd_len) = cwd_snapshot();
                let resolved = match fs::resolve(cwd_cluster, &cwd_path[..cwd_len], &pathbuf[..pathlen]) {
                    Some(r) => r,
                    None => return u64::MAX,
                };
                let abs_len = resolved.path_len as usize;
                let stat = match fs::stat(0, &resolved.path[..abs_len]) {
                    Some(s) => s,
                    None => return u64::MAX,
                };
                let fd = match fd_alloc() {
                    Some(fd) => fd,
                    None => return u64::MAX,
                };

                if stat.is_dir != 0 {
                    FDS[fd].kind = FdKind::Dir { path: resolved.path, path_len: abs_len, pos: 0 };
                } else {
                    if a1 & O_DIRECTORY != 0 { return u64::MAX; }
                    FDS[fd].kind = FdKind::File { path: resolved.path, path_len: abs_len, size: stat.size, offset: 0 };
                }
                fd as u64
            }
        }
        SYS_CLOSE => {
            if a1 < MAX_FD as u64 {
                let fd = a1 as usize;
                let result = unsafe { flush_write_fd(fd) };
                unsafe {
                    match FDS[fd].kind {
                        FdKind::PipeRead(pid) => {
                            PIPES[pid].readers = PIPES[pid].readers.saturating_sub(1);
                            if PIPES[pid].readers == 0 && PIPES[pid].writers == 0 {
                                PIPES[pid].active = false;
                            }
                        }
                        FdKind::PipeWrite(pid) => {
                            PIPES[pid].writers = PIPES[pid].writers.saturating_sub(1);
                            if PIPES[pid].readers == 0 && PIPES[pid].writers == 0 {
                                PIPES[pid].active = false;
                            }
                        }
                        _ => {}
                    }
                    FDS[fd].kind = FdKind::Free;
                }
                return result;
            }
            err(EBADF)
        }
        SYS_RENAME => {
            // a1 = ptr to "old\0new", a2 = total length (matches cube_syscall::rename)
            if a1 == 0 || a2 == 0 { return u64::MAX; }
            let mut buf = [0u8; 512];
            let len = match unsafe { copy_user_str(a1, a2, &mut buf) } {
                Some(n) => n, None => return u64::MAX,
            };
            let sep = match buf[..len].iter().position(|&b| b == 0) {
                Some(i) => i, None => return u64::MAX,
            };
            let old = &buf[..sep];
            let new = &buf[sep + 1..len];
            unsafe {
                if fs::rename(CWD_CLUSTER, old, new) { 0 } else { u64::MAX }
            }
        }
        SYS_GETDENTS => {
            let fd = a1 as usize;
            if fd >= MAX_FD || !user_range_ok(a2, a3 as usize) { return u64::MAX; }
            unsafe {
                let (path, path_len, pos) = match FDS[fd].kind {
                    FdKind::Dir { path, path_len, pos } => (path, path_len, pos),
                    _ => return u64::MAX,
                };
                let items = &mut *core::ptr::addr_of_mut!(DIR_ITEMS);
                let count = match fs::list(0, &path[..path_len], items) {
                    Some(n) => n,
                    None => return u64::MAX,
                };
                let dst = a2 as *mut u8;
                let max = a3 as usize;
                let mut written = 0usize;
                let mut next = pos;
                for j in pos..count {
                    let e: &DirItem = &items[j];
                    let nlen = e.name_len as usize;
                    let reclen = (19 + nlen + 1 + 7) & !7;
                    if written + reclen > max { break; }

                    let ent = dst.add(written);
                    *(ent as *mut u64) = e.cluster as u64;
                    *((ent.add(8)) as *mut u64) = j as u64;
                    *((ent.add(16)) as *mut u16) = reclen as u16;
                    *(ent.add(18)) = if e.attr & 0x10 != 0 { DT_DIR } else { DT_REG };
                    for i in 0..nlen { *(ent.add(19 + i)) = e.name[i]; }
                    *(ent.add(19 + nlen)) = 0;
                    written += reclen;
                    next = j + 1;
                }
                if let FdKind::Dir { ref mut pos, .. } = FDS[fd].kind {
                    *pos = next;
                }
                written as u64
            }
        }
        SYS_GETCWD => {
            // a1 = buf_ptr, a2 = len (matches cube_syscall::getcwd)
            if !user_range_ok(a1, a2 as usize) { return u64::MAX; }
            unsafe {
                let dst = a1 as *mut u8;
                let len = a2 as usize;
                let to_copy = CWD_PATH_LEN.min(len);
                for i in 0..to_copy { *dst.add(i) = CWD_PATH[i]; }
                to_copy as u64
            }
        }
        SYS_CHDIR => {
            // a1 = path_ptr, a2 = len (matches cube_syscall::chdir)
            if a1 == 0 || a2 == 0 { return u64::MAX; }
            let mut pathbuf = [0u8; MAX_PATH];
            let pathlen = match unsafe { copy_user_str(a1, a2, &mut pathbuf) } {
                Some(n) => n, None => return u64::MAX,
            };
            unsafe {
                let (cwd_cluster, cwd_path, cwd_len) = cwd_snapshot();
                let resolved = match fs::resolve(cwd_cluster, &cwd_path[..cwd_len], &pathbuf[..pathlen]) {
                    Some(r) => r,
                    None => return u64::MAX,
                };
                if resolved.is_dir == 0 { return u64::MAX; }
                CWD_CLUSTER = resolved.cluster;
                CWD_PATH = resolved.path;
                CWD_PATH_LEN = resolved.path_len as usize;
                0
            }
        }
        SYS_MKDIR => {
            // a1 = path_ptr, a2 = len, a3 = mode
            if a1 == 0 || a2 == 0 { return u64::MAX; }
            let mut pathbuf = [0u8; MAX_PATH];
            let pathlen = match unsafe { copy_user_str(a1, a2, &mut pathbuf) } {
                Some(n) => n, None => return u64::MAX,
            };
            unsafe {
                if fs::mkdir(CWD_CLUSTER, &pathbuf[..pathlen]) { 0 } else { u64::MAX }
            }
        }
        SYS_UNLINK => {
            if a1 == 0 || a2 == 0 { return u64::MAX; }
            let mut pathbuf = [0u8; MAX_PATH];
            let pathlen = match unsafe { copy_user_str(a1, a2, &mut pathbuf) } {
                Some(n) => n, None => return u64::MAX,
            };
            unsafe {
                // unlink removes only files; directories go through rmdir semantics
                if let Some(st) = fs::stat(CWD_CLUSTER, &pathbuf[..pathlen]) {
                    if st.is_dir != 0 { return u64::MAX; }
                }
                if fs::unlink(CWD_CLUSTER, &pathbuf[..pathlen]) { 0 } else { u64::MAX }
            }
        }
        SYS_DEBUG => {
            if a2 != 0 && a3 > 0 && a3 <= 0x10000 {
                // FIXME: validate the message range with user_range_ok to stop
                // kernel pointers from being printed to the serial console.
                let ptr = a2 as *const u8;
                crate::serial::send_string("[USER] ");
                for i in 0..a3 as usize {
                    unsafe { crate::serial::send_byte(*ptr.add(i)); }
                }
                crate::serial::send_string("\n");
                a3
            } else { 0 }
        }
        SYS_EXIT => {
            crate::serial::send_string("\n[SYSCALL] EXIT, code=");
            print_u64(a1);
            crate::serial::send_string("\n");
            if crate::sched::current_pid() != 0 {
                crate::sched::exit_current_with_code(a1 as i32);
            }
            unsafe {
                asm!(
                    "mov rsp, {rsp}",
                     "jmp {rip}",
                     rsp = in(reg) KERNEL_RSP,
                     rip = in(reg) crate::kernel_main_loop as u64,
                     options(noreturn),
                );
            }
        }
        // Перемещение смещения в открытом файле (lseek)
        // Редактировал: CubeDev
        SYS_LSEEK => {
            let fd = a1 as usize;
            let offset = a2 as i64;
            let whence = a3;
            if fd < 3 {
                return err(ESPIPE);
            }
            if fd >= MAX_FD {
                return err(EBADF);
            }
            unsafe {
                match FDS[fd].kind {
                    FdKind::File { path, path_len, size, offset: cur_off } => {
                        let base: i64 = match whence {
                            SEEK_SET => 0,
                            SEEK_CUR => cur_off as i64,
                            SEEK_END => size as i64,
                            _ => return err(EINVAL),
                        };
                        let next = match base.checked_add(offset) {
                            Some(v) if v >= 0 => v as u32,
                            _ => return err(EINVAL),
                        };
                        FDS[fd].kind = FdKind::File { path, path_len, size, offset: next };
                        next as u64
                    }
                    FdKind::Dir { .. } | FdKind::Write { .. } => err(EINVAL),
                    FdKind::PipeRead(_) | FdKind::PipeWrite(_) => err(ESPIPE),
                    FdKind::Free => err(EBADF),
                }
            }
        }
        // Управление границей кучи процесса (brk)
        // Редактировал: CubeDev
        SYS_BRK => {
            let new_brk = a1;
            unsafe {
                if new_brk == 0 {
                    return BRK_CUR;
                }
                if new_brk < crate::vmm::USER_HEAP_START || new_brk >= crate::vmm::USER_HEAP_LIMIT {
                    return BRK_CUR;
                }
                let page_sz = crate::memory::PAGE_SIZE as u64;
                let old_end = (BRK_CUR + page_sz - 1) & !(page_sz - 1);
                let new_end = (new_brk + page_sz - 1) & !(page_sz - 1);
                if new_end > old_end {
                    let mut addr = old_end;
                    while addr < new_end {
                        if !crate::vmm::map_current_user_zeroed(addr, true) {
                            return BRK_CUR;
                        }
                        addr += page_sz;
                    }
                } else if new_end < old_end {
                    let mut addr = new_end;
                    while addr < old_end {
                        crate::vmm::unmap_current_user(addr);
                        addr += page_sz;
                    }
                }
                BRK_CUR = new_brk;
                BRK_CUR
            }
        }
        // Анонимное отображение страниц памяти (mmap)
        // Редактировал: CubeDev
        SYS_MMAP => {
            let addr = a1;
            let len = a2;
            let prot = a3;
            let flags = a4;
            if len == 0 {
                return err(EINVAL);
            }
            if (flags & MAP_ANON) == 0 && addr == 0 {
                // Разрешаем анонимный mmap по умолчанию для простого выделения памяти
            }
            let page_sz = crate::memory::PAGE_SIZE as u64;
            let pages = (len + page_sz - 1) / page_sz;
            let writable = (prot & PROT_WRITE) != 0;
            unsafe {
                let base = if (flags & MAP_FIXED) != 0 && addr != 0 {
                    if addr % page_sz != 0 {
                        return err(EINVAL);
                    }
                    addr
                } else {
                    let aligned = (MMAP_NEXT + page_sz - 1) & !(page_sz - 1);
                    if aligned + pages * page_sz >= crate::vmm::USER_MMAP_LIMIT {
                        return err(ENOMEM);
                    }
                    MMAP_NEXT = aligned + pages * page_sz;
                    aligned
                };
                for i in 0..pages {
                    let va = base + i * page_sz;
                    if !crate::vmm::is_current_user_mapped(va) {
                        if !crate::vmm::map_current_user_zeroed(va, writable) {
                            return err(ENOMEM);
                        }
                    }
                }
                base
            }
        }
        // Освобождение отображённых страниц памяти (munmap)
        // Редактировал: CubeDev
        SYS_MUNMAP => {
            let addr = a1;
            let len = a2;
            let page_sz = crate::memory::PAGE_SIZE as u64;
            if len == 0 || addr % page_sz != 0 {
                return err(EINVAL);
            }
            let pages = (len + page_sz - 1) / page_sz;
            for i in 0..pages {
                crate::vmm::unmap_current_user(addr + i * page_sz);
            }
            0
        }
        // Метаданные открытого дескриптора (fstat)
        // Редактировал: CubeDev
        SYS_FSTAT => {
            let fd = a1 as usize;
            let stat_ptr = a2;
            if stat_ptr == 0 || !is_user_address(stat_ptr) {
                return err(EFAULT);
            }
            if fd >= MAX_FD {
                return err(EBADF);
            }
            let st = if fd < 3 {
                KernelStat {
                    st_dev: 0, st_ino: fd as u64, st_mode: S_IFCHR | 0o666,
                    st_nlink: 1, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: 0,
                    st_blksize: 4096, st_blocks: 0, st_atime: 0, st_mtime: 0, st_ctime: 0,
                }
            } else {
                unsafe {
                    match FDS[fd].kind {
                        FdKind::File { size, .. } => KernelStat {
                            st_dev: 1, st_ino: fd as u64, st_mode: S_IFREG | 0o644,
                            st_nlink: 1, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: size as u64,
                            st_blksize: 4096, st_blocks: ((size as u64) + 511) / 512, st_atime: 0, st_mtime: 0, st_ctime: 0,
                        },
                        FdKind::Dir { .. } => KernelStat {
                            st_dev: 1, st_ino: fd as u64, st_mode: S_IFDIR | 0o755,
                            st_nlink: 2, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: 0,
                            st_blksize: 4096, st_blocks: 0, st_atime: 0, st_mtime: 0, st_ctime: 0,
                        },
                        FdKind::Write { size, .. } => KernelStat {
                            st_dev: 1, st_ino: fd as u64, st_mode: S_IFREG | 0o644,
                            st_nlink: 1, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: size as u64,
                            st_blksize: 4096, st_blocks: ((size as u64) + 511) / 512, st_atime: 0, st_mtime: 0, st_ctime: 0,
                        },
                        FdKind::PipeRead(pid) | FdKind::PipeWrite(pid) => KernelStat {
                            st_dev: 0, st_ino: pid as u64, st_mode: 0o010600,
                            st_nlink: 1, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: 0,
                            st_blksize: 4096, st_blocks: 0, st_atime: 0, st_mtime: 0, st_ctime: 0,
                        },
                        FdKind::Free => return err(EBADF),
                    }
                }
            };
            unsafe { core::ptr::write(stat_ptr as *mut KernelStat, st); }
            0
        }
        // Метаданные файла по пути (stat)
        // Редактировал: CubeDev
        SYS_STAT => {
            if a1 == 0 || a2 == 0 || a3 == 0 || !is_user_address(a3) {
                return err(EFAULT);
            }
            let mut pathbuf = [0u8; MAX_PATH];
            let pathlen = match unsafe { copy_user_str(a1, a2, &mut pathbuf) } {
                Some(n) => n,
                None => return err(EFAULT),
            };
            unsafe {
                let (cwd_cluster, cwd_path, cwd_len) = cwd_snapshot();
                let resolved = match fs::resolve(cwd_cluster, &cwd_path[..cwd_len], &pathbuf[..pathlen]) {
                    Some(r) => r,
                    None => return err(ENOENT),
                };
                let abs_len = resolved.path_len as usize;
                let info = match fs::stat(0, &resolved.path[..abs_len]) {
                    Some(s) => s,
                    None => return err(ENOENT),
                };
                let st = if info.is_dir != 0 {
                    KernelStat {
                        st_dev: 1, st_ino: 1, st_mode: S_IFDIR | 0o755,
                        st_nlink: 2, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: 0,
                        st_blksize: 4096, st_blocks: 0, st_atime: 0, st_mtime: 0, st_ctime: 0,
                    }
                } else {
                    KernelStat {
                        st_dev: 1, st_ino: 1, st_mode: S_IFREG | 0o644,
                        st_nlink: 1, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: info.size as u64,
                        st_blksize: 4096, st_blocks: ((info.size as u64) + 511) / 512, st_atime: 0, st_mtime: 0, st_ctime: 0,
                    }
                };
                core::ptr::write(a3 as *mut KernelStat, st);
            }
            0
        }
        // Управление флагами дескриптора (fcntl)
        // Редактировал: CubeDev
        SYS_FCNTL => {
            let fd = a1 as usize;
            let cmd = a2;
            let arg = a3 as usize;
            if fd >= MAX_FD {
                return err(EBADF);
            }
            unsafe {
                if fd >= 3 {
                    if let FdKind::Free = FDS[fd].kind {
                        return err(EBADF);
                    }
                }
                match cmd {
                    F_DUPFD => {
                        let start = arg.max(3);
                        for i in start..MAX_FD {
                            if let FdKind::Free = FDS[i].kind {
                                FDS[i].kind = FDS[fd].kind;
                                return i as u64;
                            }
                        }
                        err(24) // EMFILE
                    }
                    F_GETFD | F_GETFL => 0,
                    F_SETFD | F_SETFL => 0,
                    _ => err(EINVAL),
                }
            }
        }
        // Идентификатор текущего процесса (getpid)
        // Редактировал: CubeDev
        SYS_GETPID => {
            crate::sched::current_pid()
        }
        // Текущее время по таймеру APIC 100 Hz (clock_gettime)
        // Редактировал: CubeDev
        SYS_CLOCK_GETTIME => {
            let tp_ptr = a2;
            if tp_ptr == 0 || !is_user_address(tp_ptr) {
                return err(EFAULT);
            }
            let ticks = crate::idt::TICKS.load(core::sync::atomic::Ordering::Relaxed);
            let ts = TimeSpec {
                tv_sec: (ticks / 100) as i64,
                tv_nsec: ((ticks % 100) * 10_000_000) as i64,
            };
            unsafe { core::ptr::write(tp_ptr as *mut TimeSpec, ts); }
            0
        }
        // Пауза выполнения процесса (nanosleep)
        // Редактировал: CubeDev
        SYS_NANOSLEEP => {
            let req_ptr = a1;
            if req_ptr == 0 || !is_user_address(req_ptr) {
                return err(EFAULT);
            }
            let req = unsafe { core::ptr::read(req_ptr as *const TimeSpec) };
            if req.tv_sec < 0 || req.tv_nsec < 0 || req.tv_nsec >= 1_000_000_000 {
                return err(EINVAL);
            }
            let wait_ticks = (req.tv_sec as u64) * 100 + ((req.tv_nsec as u64) + 9_999_999) / 10_000_000;
            let start = crate::idt::TICKS.load(core::sync::atomic::Ordering::Relaxed);
            let target = start + wait_ticks;
            while crate::idt::TICKS.load(core::sync::atomic::Ordering::Relaxed) < target {
                unsafe { core::arch::asm!("sti; hlt; cli"); }
            }
            0
        }
        // Создание однонаправленного канала (pipe)
        // Редактировал: CubeDev
        SYS_PIPE => {
            if a1 == 0 || !is_user_address(a1) {
                return err(EFAULT);
            }
            unsafe {
                let mut pipe_idx = None;
                for i in 0..MAX_PIPES {
                    if !PIPES[i].active {
                        PIPES[i] = PipeSlot::empty();
                        PIPES[i].active = true;
                        PIPES[i].readers = 1;
                        PIPES[i].writers = 1;
                        pipe_idx = Some(i);
                        break;
                    }
                }
                let pid = match pipe_idx {
                    Some(p) => p,
                    None => return err(EMFILE),
                };
                let rfd = match fd_alloc() {
                    Some(f) => f,
                    None => {
                        PIPES[pid].active = false;
                        return err(EMFILE);
                    }
                };
                FDS[rfd].kind = FdKind::PipeRead(pid);
                let wfd = match fd_alloc() {
                    Some(f) => f,
                    None => {
                        FDS[rfd].kind = FdKind::Free;
                        PIPES[pid].active = false;
                        return err(EMFILE);
                    }
                };
                FDS[wfd].kind = FdKind::PipeWrite(pid);
                let dst = a1 as *mut i32;
                *dst = rfd as i32;
                *dst.add(1) = wfd as i32;
            }
            0
        }
        // Дублирование файлового дескриптора (dup)
        // Редактировал: CubeDev
        SYS_DUP => {
            let oldfd = a1 as usize;
            if oldfd >= MAX_FD {
                return err(EBADF);
            }
            unsafe {
                if oldfd >= 3 {
                    if let FdKind::Free = FDS[oldfd].kind {
                        return err(EBADF);
                    }
                }
                let newfd = match fd_alloc() {
                    Some(f) => f,
                    None => return err(EMFILE),
                };
                FDS[newfd].kind = FDS[oldfd].kind;
                match FDS[newfd].kind {
                    FdKind::PipeRead(pid) => PIPES[pid].readers += 1,
                    FdKind::PipeWrite(pid) => PIPES[pid].writers += 1,
                    _ => {}
                }
                newfd as u64
            }
        }
        // Дублирование файлового дескриптора в указанный номер (dup2)
        // Редактировал: CubeDev
        SYS_DUP2 => {
            let oldfd = a1 as usize;
            let newfd = a2 as usize;
            if oldfd >= MAX_FD || newfd >= MAX_FD {
                return err(EBADF);
            }
            unsafe {
                if oldfd >= 3 {
                    if let FdKind::Free = FDS[oldfd].kind {
                        return err(EBADF);
                    }
                }
                if oldfd == newfd {
                    return newfd as u64;
                }
                match FDS[newfd].kind {
                    FdKind::PipeRead(pid) => PIPES[pid].readers = PIPES[pid].readers.saturating_sub(1),
                    FdKind::PipeWrite(pid) => PIPES[pid].writers = PIPES[pid].writers.saturating_sub(1),
                    _ => {}
                }
                FDS[newfd].kind = FDS[oldfd].kind;
                match FDS[newfd].kind {
                    FdKind::PipeRead(pid) => PIPES[pid].readers += 1,
                    FdKind::PipeWrite(pid) => PIPES[pid].writers += 1,
                    _ => {}
                }
                newfd as u64
            }
        }
        // Идентификатор родительского процесса (getppid)
        // Редактировал: CubeDev
        SYS_GETPPID => {
            crate::sched::current_ppid()
        }
        // Клонирование адресного пространства процесса (fork)
        // Редактировал: CubeDev
        SYS_FORK => {
            let child_pml4 = match crate::vmm::clone_current_user_space() {
                Some(p) => p,
                None => return err(ENOMEM),
            };
            let kframe = match crate::memory::allocate_frame() {
                Some(f) => f,
                None => return err(ENOMEM),
            };
            let kstack = crate::memory::PHYS_MAP_BASE + kframe.start_address().as_u64();
            unsafe {
                match crate::sched::spawn_user(
                    child_pml4,
                    USER_RIP,
                    USER_RSP,
                    kstack,
                    1,
                    crate::sched::Qos::Interactive,
                    b"fork_child",
                ) {
                    Some(pid) => pid,
                    None => {
                        crate::memory::deallocate_frame(kframe);
                        err(EAGAIN)
                    }
                }
            }
        }
        // Создание потока в текущем адресном пространстве (clone)
        // Редактировал: CubeDev
        SYS_CLONE => {
            let child_rip = a1;
            let child_rsp = a2;
            if child_rip == 0 || child_rsp == 0 || !is_user_address(child_rip) || !is_user_address(child_rsp) {
                return err(EINVAL);
            }
            let kframe = match crate::memory::allocate_frame() {
                Some(f) => f,
                None => return err(ENOMEM),
            };
            let kstack = crate::memory::PHYS_MAP_BASE + kframe.start_address().as_u64();
            let cr3 = crate::sched::current_cr3();
            match crate::sched::spawn_user(
                cr3,
                child_rip,
                child_rsp,
                kstack,
                1,
                crate::sched::Qos::Interactive,
                b"thread",
            ) {
                Some(pid) => pid,
                None => {
                    crate::memory::deallocate_frame(kframe);
                    err(EAGAIN)
                }
            }
        }
        // Замена образа текущего процесса новым ELF-файлом (execve)
        // Редактировал: CubeDev
        SYS_EXECVE => {
            if a1 == 0 || a2 == 0 {
                return err(EFAULT);
            }
            let mut pathbuf = [0u8; 256];
            let pathlen = match unsafe { copy_user_str(a1, a2, &mut pathbuf) } {
                Some(n) => n,
                None => return err(EFAULT),
            };
            let path_str = match core::str::from_utf8(&pathbuf[..pathlen]) {
                Ok(s) => s,
                Err(_) => return err(EINVAL),
            };
            let program_buf = unsafe { &mut crate::loader::PROGRAM_BUF.0 };
            let size = match crate::fs::read(0, &pathbuf[..pathlen], 0, program_buf) {
                Some(n) => n,
                None => return err(ENOENT),
            };
            let mut aspace = match crate::vmm::AddressSpace::new() {
                Some(a) => a,
                None => return err(ENOMEM),
            };
            match crate::loader::spawn_program(&mut aspace, &program_buf[..size], path_str, crate::sched::Qos::Interactive) {
                Some(pid) => pid,
                None => {
                    crate::vmm::destroy_pml4(aspace.pml4_phys());
                    err(ENOENT)
                }
            }
        }
        // Ожидание завершения дочернего процесса (waitpid / wait4)
        // Редактировал: CubeDev
        SYS_WAIT4 => {
            let pid = a1 as i64;
            let status_ptr = a2 as *mut i32;
            if a2 != 0 && !is_user_address(a2) {
                return err(EFAULT);
            }
            let ret = crate::sched::wait_pid(pid, status_ptr, a3);
            if ret < 0 { err(-ret) } else { ret as u64 }
        }
        // Быстрый пользовательский мьютекс (futex: FUTEX_WAIT=0, FUTEX_WAKE=1)
        // Редактировал: CubeDev
        SYS_FUTEX => {
            let uaddr = a1;
            let op = a2 & 0x7F;
            let val = a3 as u32;
            if uaddr == 0 || !is_user_address(uaddr) || (uaddr & 3) != 0 {
                return err(EFAULT);
            }
            let atom = unsafe { &*(uaddr as *const core::sync::atomic::AtomicU32) };
            match op {
                0 => {
                    // FUTEX_WAIT: уступаем кванты, пока значение совпадает с ожидаемым
                    if atom.load(core::sync::atomic::Ordering::Acquire) != val {
                        return err(EAGAIN);
                    }
                    let mut spins = 0u32;
                    while atom.load(core::sync::atomic::Ordering::Acquire) == val && spins < 1000 {
                        crate::sched::tick();
                        unsafe { asm!("sti; hlt; cli"); }
                        spins += 1;
                    }
                    0
                }
                1 => {
                    // FUTEX_WAKE: пробуждаем планировщик
                    crate::sched::tick();
                    a3
                }
                _ => err(ENOSYS),
            }
        }
        // Отправка сигнала процессу (kill)
        // Редактировал: CubeDev
        SYS_KILL => {
            let ret = crate::sched::send_signal(a1, a2 as u32);
            if ret < 0 { err(-ret) } else { 0 }
        }
        // Регистрация обработчика сигнала (sigaction)
        // Редактировал: CubeDev
        SYS_SIGACTION => {
            let ret = crate::sched::set_sigaction(a1 as u32, a2);
            if ret < 0 { err(-ret) } else { ret as u64 }
        }
        // Изменение маски сигналов (sigprocmask)
        // Редактировал: CubeDev
        SYS_SIGPROCMASK => {
            let how = a1;
            let new_set = if a2 != 0 {
                if !is_user_address(a2) { return err(EFAULT); }
                Some(unsafe { *(a2 as *const u64) })
            } else {
                None
            };
            let old_ptr = if a3 != 0 {
                if !is_user_address(a3) { return err(EFAULT); }
                a3 as *mut u64
            } else {
                core::ptr::null_mut()
            };
            let ret = crate::sched::update_sigprocmask(how, new_set, old_ptr);
            if ret < 0 { err(-ret) } else { 0 }
        }
        SYS_FB_INFO => {
            let size = core::mem::size_of::<crate::fb::FbInfo>();
            if a1 == 0 || a2 < size as u64 || !user_range_ok(a1, size) {
                return u64::MAX;
            }
            match crate::fb::info() {
                Some(info) => {
                    unsafe {
                        core::ptr::write_unaligned(a1 as *mut crate::fb::FbInfo, info);
                    }
                    0
                }
                None => u64::MAX,
            }
        }
        SYS_FB_MAP => match crate::fb::map_current() {
            Some(addr) => addr,
            None => u64::MAX,
        },
        SYS_EXEC => {
            // a1 = ptr to "path\\0", a2 = total length (включая \\0)
            if a1 == 0 || a2 == 0 || a2 > 512 {
                return u64::MAX;
            }

            // Копируем путь из user space
            let mut path_buf = [0u8; 512];
            let len = match unsafe { copy_user_str(a1, a2, &mut path_buf) } {
                Some(n) => n,
                None => return u64::MAX,
            };

            // Проверка: строка должна содержать нулевой терминатор
            if path_buf[..len].iter().all(|&b| b != 0) {
                return u64::MAX;
            }

            let path = match core::str::from_utf8(&path_buf[..len]) {
                Ok(s) => s.trim_end_matches('\0'),
                Err(_) => return u64::MAX,
            };

            let program_buf = unsafe { &mut crate::loader::PROGRAM_BUF.0 };
            const START_DIR: u32 = 0;
            let size = match crate::fs::read(START_DIR, path.as_bytes(), 0, program_buf) {
                Some(n) => n,
                None => return u64::MAX,
            };
            if size < 4 || program_buf[0..4] != [0x7F, b'E', b'L', b'F'] {
                return u64::MAX;
            }


            // Создаём новое адресное пространство
            let mut aspace = match crate::vmm::AddressSpace::new() {
                Some(a) => a,
                None => {
                    crate::serial::send_string("[SYSCALL] EXEC: failed to create AddressSpace\n");
                    return u64::MAX;
                }
            };

            // Загружаем и запускаем программу
            match crate::loader::spawn_program(&mut aspace, &program_buf[..size], path, crate::sched::Qos::Interactive) {
                Some(pid) => {
                    crate::serial::send_string("[SYSCALL] EXEC: launched ");
                    crate::serial::send_string(path);
                    crate::serial::send_string(" as pid=");

                    // Вывод PID (без внешних утилит)
                    let mut temp = [0u8; 20];
                    let mut i = 19;
                    let mut n = pid as usize;
                    if n == 0 {
                        temp[i] = b'0';
                        i -= 1;
                    } else {
                        while n > 0 && i > 0 {
                            temp[i] = b'0' + (n % 10) as u8;
                            n /= 10;
                            i -= 1;
                        }
                    }
                    crate::serial::send_string(core::str::from_utf8(&temp[i+1..]).unwrap_or("?"));
                    crate::serial::send_string("\n");

                    pid as u64
                }
                None => {
                    // Ошибка загрузки — освобождаем ресурсы
                    crate::vmm::destroy_pml4(aspace.pml4_phys());
                    u64::MAX
                }
            }
        }
        SYS_LOAD_DRIVER => {
            if a1 == 0 || a2 == 0 || a2 > 512 {
                return u64::MAX;
            }
            let mut path_buf = [0u8; 512];
            let len = match unsafe { copy_user_str(a1, a2, &mut path_buf) } {
                Some(len) => len,
                None => return u64::MAX,
            };
            if path_buf[..len].iter().all(|&b| b != 0) {
                return u64::MAX;
            }
            let path = match core::str::from_utf8(&path_buf[..len]) {
                Ok(s) => s.trim_end_matches('\0'),
                Err(_) => return u64::MAX,
            };
            match crate::driver::load(&FSManager::new(), path) {
                Some(pid) => pid,
                None => u64::MAX,
            }
        }
        SYS_DRIVER_COUNT => crate::driver::count() as u64,
        SYS_DRIVER_INFO => {
            if !user_range_ok(a2, crate::driver::DRIVER_INFO_SIZE) {
                return u64::MAX;
            }
            let mut info = [0u8; crate::driver::DRIVER_INFO_SIZE];
            if !crate::driver::info(a1 as usize, &mut info) {
                return u64::MAX;
            }
            unsafe {
                core::ptr::copy_nonoverlapping(info.as_ptr(), a2 as *mut u8, info.len());
            }
            0
        }
        _ => {
            crate::serial::send_string("[SYSCALL] unknown num=");
            print_u64(num);
            crate::serial::send_string("\n");
            err(ENOSYS)
        }
    }
}
