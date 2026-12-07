// src/cube_core/syscall.rs
use core::arch::asm;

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
pub const SYS_DEBUG:       u64 = 78;
pub const SYS_GETPPID:     u64 = 110;
pub const SYS_FUTEX:       u64 = 202;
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
const O_RDONLY:    u64 = 0o0;
const O_WRONLY:    u64 = 0o1;
const O_RDWR:      u64 = 0o2;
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

#[derive(Copy, Clone)]
enum FdKind {
    Free,
    File { cluster: u32, size: u32, offset: u32 },
    Dir  { cluster: u32 },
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

static mut FDS: [Fd; MAX_FD] = [Fd { kind: FdKind::Free }; MAX_FD];

// Текущая директория
static mut CWD_CLUSTER: u32 = 0;
static mut CWD_PATH:    [u8; 256] = [0; 256];
static mut CWD_PATH_LEN: usize = 1;

// Ссылки на FS и ATA
static mut FS_PTR:  *const crate::fs::FSManager = core::ptr::null();
static mut ATA_PTR: *const crate::ata::AtaDrive  = core::ptr::null();

unsafe fn fs() -> &'static crate::fs::FSManager { &*FS_PTR }
unsafe fn ata() -> &'static crate::ata::AtaDrive { &*ATA_PTR }

pub fn set_fs_refs(fs: *const crate::fs::FSManager, ata: *const crate::ata::AtaDrive) {
    unsafe {
        FS_PTR = fs;
        ATA_PTR = ata;
        if let Some(ref f) = (*fs).fat32 {
            CWD_CLUSTER = f.bpb.root_cluster;
        }
        CWD_PATH[0] = b'/';
        CWD_PATH_LEN = 1;
    }
}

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

pub fn init_syscall(kernel_rsp: u64) {
    unsafe {
        KERNEL_RSP = kernel_rsp;

        let efer = rdmsr(IA32_EFER);
        wrmsr(IA32_EFER, efer | 1);

        /*wrmsr(IA32_STAR, (0x08u64 << 48) | (0x18u64 << 32));*/
        // Закомментировал: CubeDev
        // STAR[47:32] = 0x08 (Kernel CS=0x08, SS=0x10), STAR[63:48] = 0x10
        // Редактировал: CubeDev
        wrmsr(IA32_STAR, (0x10u64 << 48) | (0x08u64 << 32));
        wrmsr(IA32_LSTAR, syscall_entry as u64);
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
        // сохранить user RSP/RIP, переключиться на kernel RSP
        // Редактировал: CubeDev
        "mov [rip + {user_rsp}], rsp",
        "mov [rip + {user_rip}], rcx",
        "mov rsp, [rip + {kernel_rsp}]",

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

        // iretq-фрейм: SS, RSP, RFLAGS, CS, RIP
        "push 0x23",
        "push qword ptr [rip + {user_rsp}]",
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

unsafe fn copy_user_str(ptr: u64, len: u64, out: &mut [u8]) -> Option<usize> {
    if ptr == 0 || len == 0 || len as usize > out.len() {
        return None;
    }
    // Защита от обращения к памяти ядра из Ring 3
    if !is_user_address(ptr) || !is_user_address(ptr + len - 1) {
        return None;
    }
    let src = ptr as *const u8;
    for i in 0..len as usize {
        out[i] = *src.add(i);
    }
    Some(len as usize)
}

fn part_len(p: &[u8; 32]) -> usize {
    p.iter().position(|&b| b == 0).unwrap_or(32)
}

unsafe fn resolve_path(path: &[u8]) -> Option<(u32, [u8; 11])> {
    let fs = fs();
    let fat = fs.fat32.as_ref()?;

    if path == b"/" {
        return Some((fat.bpb.root_cluster, *b"           "));
    }

    let mut dir_cluster = if path.first() == Some(&b'/') {
        fat.bpb.root_cluster
    } else {
        CWD_CLUSTER
    };

    let mut parts: [[u8; 32]; 16] = [[0; 32]; 16];
    let mut nparts = 0;
    let mut cur_len = 0;
    for &b in path {
        if b == b'/' {
            if cur_len > 0 { nparts += 1; cur_len = 0; }
        } else if cur_len < 32 && nparts < 16 {
            parts[nparts][cur_len] = b;
            cur_len += 1;
        }
    }
    if cur_len > 0 { nparts += 1; }
    if nparts == 0 { return None; }

    for i in 0..nparts.saturating_sub(1) {
        let l = part_len(&parts[i]);
        let comp = &parts[i][..l];
        let name83 = crate::fs::fat32::Fat32::name_to_83(core::str::from_utf8(comp).ok()?)?;
        let mut entries = [crate::fs::fat32::FatDirEntry::new(); 64];
        let count = fat.list_dir_entries(ata(), dir_cluster, &mut entries);
        let mut found = false;
        for j in 0..count {
            if entries[j].name == name83 && entries[j].is_directory() {
                dir_cluster = entries[j].cluster();
                found = true;
                break;
            }
        }
        if !found { return None; }
    }

    let last = nparts - 1;
    let l = part_len(&parts[last]);
    let comp = &parts[last][..l];
    let name83 = crate::fs::fat32::Fat32::name_to_83(core::str::from_utf8(comp).ok()?)?;
    Some((dir_cluster, name83))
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

// === Главный dispatcher ===

#[no_mangle]
/*extern "C" fn syscall_dispatch(num: u64, a1: u64, a2: u64, a3: u64) -> u64 {*/
// Закомментировал: CubeDev
extern "C" fn syscall_dispatch(num: u64, a1: u64, a2: u64, a3: u64, a4: u64, _a5: u64) -> u64 {
    match num {
        SYS_WRITE => {
            if a1 <= 2 && a2 != 0 && a3 > 0 && a3 <= 0x10000 {
                let ptr = a2 as *const u8;
                for i in 0..a3 as usize {
                    unsafe {
                        let ch = *ptr.add(i);
                        crate::serial::send_byte(ch);
                        crate::vesa_log::console_putc(ch);
                    }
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

            // stdin — клавиатура (без sti/hlt!)
            if fd == 0 {
                let buf = a2 as *mut u8;
                let max = a3 as usize;
                let mut n = 0usize;
                // Читаем только то, что уже есть в буфере, не блокируя ядро
                while n < max {
                    if let Some(sc) = crate::interrupts::keyboard_pop() {
                        if let Some(ch) = scancode_to_ascii(sc) {
                            unsafe { *buf.add(n) = ch; }
                            n += 1;
                            unsafe { crate::serial::send_byte(ch); }
                            if ch == b'\n' { break; }
                        }
                    } else {
                        /*// Данных нет, выходим. Шелл сам решит, что делать (повторить или отдать квант)
                        break;*/
                        // Закомментировал: CubeDev
                        // Для POSIX read(0) возврат 0 означает EOF; ждём хотя бы 1 символ
                        // Редактировал: CubeDev
                        if n == 0 {
                            unsafe { asm!("sti; hlt; cli"); }
                            continue;
                        }
                        break;
                    }
                }
                return n as u64;
            }

            // Чтение из файлов
            if fd >= MAX_FD { return u64::MAX; }

            unsafe {
                match FDS[fd].kind {
                    FdKind::File { cluster, size, offset } => {
                        let remaining = size.saturating_sub(offset) as usize;
                        let to_read = (a3 as usize).min(remaining);
                        if to_read == 0 { return 0; }
                        let fat = match fs().fat32.as_ref() {
                            Some(f) => f,
                            None => return u64::MAX,
                        };
                        let mut tmp = [0u8; 65536];
                        if fat.read_file(ata(), cluster, &mut tmp, size).is_none() {
                            return u64::MAX;
                        }
                        let dst = a2 as *mut u8;
                        for i in 0..to_read {
                            *dst.add(i) = tmp[offset as usize + i];
                        }
                        if let FdKind::File { ref mut offset, .. } = FDS[fd].kind {
                            *offset += to_read as u32;
                        }
                        to_read as u64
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
                    FdKind::Free => err(EBADF),
                }
            }
        }
        SYS_OPEN => {
            // a1 = flags, a2 = path_ptr, a3 = path_len
            if a2 == 0 || a3 == 0 { return u64::MAX; }
            let mut pathbuf = [0u8; 256];
            let pathlen = match unsafe { copy_user_str(a2, a3, &mut pathbuf) } {
                Some(n) => n, None => return u64::MAX,
            };
            let path = &pathbuf[..pathlen];
            unsafe {
                let resolved = match resolve_path(path) { Some(r) => r, None => return u64::MAX };
                let (dir_cluster, name83) = resolved;
                let fat = match fs().fat32.as_ref() { Some(f) => f, None => return u64::MAX };

                if dir_cluster == fat.bpb.root_cluster && name83 == *b"           " {
                    if let Some(fd) = fd_alloc() {
                        FDS[fd].kind = FdKind::Dir { cluster: fat.bpb.root_cluster };
                        return fd as u64;
                    }
                    return u64::MAX;
                }

                let mut entries = [crate::fs::fat32::FatDirEntry::new(); 64];
                let count = fat.list_dir_entries(ata(), dir_cluster, &mut entries);
                for j in 0..count {
                    if entries[j].name == name83 {
                        if entries[j].is_directory() {
                            if a1 & O_DIRECTORY != 0 || a1 & O_RDONLY != 0 {
                                if let Some(fd) = fd_alloc() {
                                    FDS[fd].kind = FdKind::Dir { cluster: entries[j].cluster() };
                                    return fd as u64;
                                }
                            }
                        } else {
                            if let Some(fd) = fd_alloc() {
                                FDS[fd].kind = FdKind::File {
                                    cluster: entries[j].cluster(),
                                    size: entries[j].size,
                                    offset: 0,
                                };
                                return fd as u64;
                            }
                        }
                        return u64::MAX;
                    }
                }
                u64::MAX
            }
        }
        SYS_CLOSE => {
            if a1 < MAX_FD as u64 {
                unsafe {
                    let fd = a1 as usize;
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
                    return 0;
                }
            }
            err(EBADF)
        }
        SYS_GETDENTS => {
            let fd = a1 as usize;
            if fd >= MAX_FD || a2 == 0 || a3 == 0 { return u64::MAX; }
            unsafe {
                let cluster = match FDS[fd].kind {
                    FdKind::Dir { cluster } => cluster,
                    _ => return u64::MAX,
                };
                let fat = match fs().fat32.as_ref() { Some(f) => f, None => return u64::MAX };
                let mut entries = [crate::fs::fat32::FatDirEntry::new(); 64];
                let count = fat.list_dir_entries(ata(), cluster, &mut entries);
                let dst = a2 as *mut u8;
                let max = a3 as usize;
                let mut written = 0usize;
                for j in 0..count {
                    let e = &entries[j];
                    let mut name = [0u8; 13];
                    let nlen = e.name_to_buf(&mut name);
                    let reclen = (19 + nlen + 1 + 7) & !7;
                    if written + reclen > max { break; }

                    let ent = dst.add(written);
                    *(ent as *mut u64) = e.cluster() as u64;
                    *((ent.add(8)) as *mut u64) = j as u64;
                    *((ent.add(16)) as *mut u16) = reclen as u16;
                    *(ent.add(18)) = if e.is_directory() { DT_DIR } else { DT_REG };
                    for i in 0..nlen { *(ent.add(19 + i)) = name[i]; }
                    *(ent.add(19 + nlen)) = 0;
                    written += reclen;
                }
                written as u64
            }
        }
        SYS_GETCWD => {
            if a2 == 0 || a3 == 0 { return u64::MAX; }
            unsafe {
                let dst = a2 as *mut u8;
                let len = a3 as usize;
                let to_copy = CWD_PATH_LEN.min(len);
                for i in 0..to_copy { *dst.add(i) = CWD_PATH[i]; }
                to_copy as u64
            }
        }
        SYS_CHDIR => {
            if a2 == 0 || a3 == 0 { return u64::MAX; }
            let mut pathbuf = [0u8; 256];
            let pathlen = match unsafe { copy_user_str(a2, a3, &mut pathbuf) } {
                Some(n) => n, None => return u64::MAX,
            };
            let path = &pathbuf[..pathlen];
            unsafe {
                if path == b".." {
                    let fat = match fs().fat32.as_ref() { Some(f) => f, None => return u64::MAX };
                    let mut entries = [crate::fs::fat32::FatDirEntry::new(); 64];
                    let count = fat.list_dir_entries(ata(), CWD_CLUSTER, &mut entries);
                    for j in 0..count {
                        if entries[j].name == *b"..         " {
                            CWD_CLUSTER = if entries[j].cluster() == 0 {
                                fat.bpb.root_cluster
                            } else { entries[j].cluster() };
                            let mut i = CWD_PATH_LEN;
                            while i > 1 && CWD_PATH[i - 1] != b'/' { i -= 1; }
                            CWD_PATH_LEN = i;
                            return 0;
                        }
                    }
                    return u64::MAX;
                }
                let resolved = match resolve_path(path) { Some(r) => r, None => return u64::MAX };
                let (dir_cluster, name83) = resolved;
                let fat = match fs().fat32.as_ref() { Some(f) => f, None => return u64::MAX };
                let mut entries = [crate::fs::fat32::FatDirEntry::new(); 64];
                let count = fat.list_dir_entries(ata(), dir_cluster, &mut entries);
                for j in 0..count {
                    if entries[j].name == name83 && entries[j].is_directory() {
                        CWD_CLUSTER = entries[j].cluster();
                        if CWD_PATH_LEN + 1 + pathlen <= CWD_PATH.len() {
                            CWD_PATH[CWD_PATH_LEN] = b'/';
                            for i in 0..pathlen { CWD_PATH[CWD_PATH_LEN + 1 + i] = path[i]; }
                            CWD_PATH_LEN += 1 + pathlen;
                        }
                        return 0;
                    }
                }
                u64::MAX
            }
        }
        SYS_MKDIR => {
            // a1 = path_ptr, a2 = len, a3 = mode
            if a1 == 0 || a2 == 0 { return u64::MAX; }
            let mut pathbuf = [0u8; 256];
            let pathlen = match unsafe { copy_user_str(a1, a2, &mut pathbuf) } {
                Some(n) => n, None => return u64::MAX,
            };
            let path = &pathbuf[..pathlen];
            unsafe {
                let resolved = match resolve_path(path) { Some(r) => r, None => return u64::MAX };
                let (dir_cluster, name83) = resolved;
                let fat = match fs().fat32.as_ref() { Some(f) => f, None => return u64::MAX };
                if fat.create_dir(ata(), dir_cluster, &name83).is_some() { 0 } else { u64::MAX }
            }
        }
        SYS_UNLINK => {
            if a1 == 0 || a2 == 0 { return u64::MAX; }
            let mut pathbuf = [0u8; 256];
            let pathlen = match unsafe { copy_user_str(a1, a2, &mut pathbuf) } {
                Some(n) => n, None => return u64::MAX,
            };
            let path = &pathbuf[..pathlen];
            unsafe {
                let resolved = match resolve_path(path) { Some(r) => r, None => return u64::MAX };
                let (dir_cluster, name83) = resolved;
                let fat = match fs().fat32.as_ref() { Some(f) => f, None => return u64::MAX };
                if fat.delete_file(ata(), dir_cluster, &name83) { 0 } else { u64::MAX }
            }
        }
        SYS_DEBUG => {
            if a2 != 0 && a3 > 0 && a3 <= 0x10000 {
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
                    FdKind::File { cluster, size, offset: cur_off } => {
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
                        FDS[fd].kind = FdKind::File { cluster, size, offset: next };
                        next as u64
                    }
                    FdKind::Dir { .. } => err(EINVAL),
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
                let page_sz = crate::checks::PAGE_SIZE;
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
            let page_sz = crate::checks::PAGE_SIZE;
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
            let page_sz = crate::checks::PAGE_SIZE;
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
                        FdKind::File { cluster, size, .. } => KernelStat {
                            st_dev: 1, st_ino: cluster as u64, st_mode: S_IFREG | 0o644,
                            st_nlink: 1, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: size as u64,
                            st_blksize: 4096, st_blocks: ((size as u64) + 511) / 512, st_atime: 0, st_mtime: 0, st_ctime: 0,
                        },
                        FdKind::Dir { cluster } => KernelStat {
                            st_dev: 1, st_ino: cluster as u64, st_mode: S_IFDIR | 0o755,
                            st_nlink: 2, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: 0,
                            st_blksize: 4096, st_blocks: 0, st_atime: 0, st_mtime: 0, st_ctime: 0,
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
            let mut pathbuf = [0u8; 256];
            let pathlen = match unsafe { copy_user_str(a1, a2, &mut pathbuf) } {
                Some(n) => n,
                None => return err(EFAULT),
            };
            let path = &pathbuf[..pathlen];
            unsafe {
                let resolved = match resolve_path(path) {
                    Some(r) => r,
                    None => return err(2), // ENOENT
                };
                let (dir_cluster, name83) = resolved;
                let fat = match fs().fat32.as_ref() {
                    Some(f) => f,
                    None => return err(5), // EIO
                };
                let st = if name83 == *b"           " {
                    KernelStat {
                        st_dev: 1, st_ino: dir_cluster as u64, st_mode: S_IFDIR | 0o755,
                        st_nlink: 2, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: 0,
                        st_blksize: 4096, st_blocks: 0, st_atime: 0, st_mtime: 0, st_ctime: 0,
                    }
                } else {
                    let mut entries = [crate::fs::fat32::FatDirEntry::new(); 64];
                    let count = fat.list_dir_entries(ata(), dir_cluster, &mut entries);
                    let mut found: Option<KernelStat> = None;
                    for j in 0..count {
                        if entries[j].name == name83 {
                            found = Some(if entries[j].is_directory() {
                                KernelStat {
                                    st_dev: 1, st_ino: entries[j].cluster() as u64, st_mode: S_IFDIR | 0o755,
                                    st_nlink: 2, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: 0,
                                    st_blksize: 4096, st_blocks: 0, st_atime: 0, st_mtime: 0, st_ctime: 0,
                                }
                            } else {
                                KernelStat {
                                    st_dev: 1, st_ino: entries[j].cluster() as u64, st_mode: S_IFREG | 0o644,
                                    st_nlink: 1, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: entries[j].size as u64,
                                    st_blksize: 4096, st_blocks: ((entries[j].size as u64) + 511) / 512, st_atime: 0, st_mtime: 0, st_ctime: 0,
                                }
                            });
                            break;
                        }
                    }
                    match found {
                        Some(st_val) => st_val,
                        None => return err(2), // ENOENT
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
            let kstack = match crate::memory::alloc_page() {
                Some(p) => p,
                None => return err(ENOMEM),
            };
            unsafe {
                match crate::sched::spawn_user(
                    child_pml4,
                    USER_RIP,
                    USER_RSP,
                    kstack,
                    crate::sched::Qos::Interactive,
                    b"fork_child",
                ) {
                    Some(pid) => pid,
                    None => {
                        crate::memory::free_page(kstack);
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
            let kstack = match crate::memory::alloc_page() {
                Some(p) => p,
                None => return err(ENOMEM),
            };
            let cr3 = crate::sched::current_cr3();
            match crate::sched::spawn_user(
                cr3,
                child_rip,
                child_rsp,
                kstack,
                crate::sched::Qos::Interactive,
                b"thread",
            ) {
                Some(pid) => pid,
                None => {
                    crate::memory::free_page(kstack);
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
            unsafe {
                if !crate::loader::exec(ata(), fs(), path_str) {
                    return err(ENOENT);
                }
            }
            0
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
        _ => {
            crate::serial::send_string("[SYSCALL] unknown num=");
            print_u64(num);
            crate::serial::send_string("\n");
            err(ENOSYS)
        }
    }
}
