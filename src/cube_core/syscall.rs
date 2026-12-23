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
pub const SYS_RMDIR:         u64 = 105;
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
const ENOTDIR: i64 = 20;
const EISDIR:  i64 = 21;
const ENOEXEC: i64 = 8;
const EEXIST: i64 = 17;
const ESPIPE: i64 = 29;
const EPIPE:  i64 = 32;
const ENOSYS: i64 = 38;
const ENOTEMPTY: i64 = 39;
const ENOSPC: i64 = 28;
const ENOTTY: i64 = 25;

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
static mut USER_R10:   u64 = 0;
static mut USER_RBX:   u64 = 0;
static mut USER_RBP:   u64 = 0;
static mut USER_R12:   u64 = 0;
static mut USER_R13:   u64 = 0;
static mut USER_R14:   u64 = 0;
static mut USER_R15:   u64 = 0;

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

// файлы, открытые на запись, правятся в памяти и сбрасываются на диск при закрытии; слоты общие для dup/exec
const WRITE_LIMIT: usize = 4096;
const MAX_WRITE_SLOTS: usize = 32;
static mut WRITE_BUFS: [[u8; WRITE_LIMIT]; MAX_WRITE_SLOTS] = [[0; WRITE_LIMIT]; MAX_WRITE_SLOTS];
static mut WRITE_REF: [u8; MAX_WRITE_SLOTS] = [0; MAX_WRITE_SLOTS];
// позиция и длина общие для всех dup одного слота, как у обычного файла
static mut WRITE_POS: [usize; MAX_WRITE_SLOTS] = [0; MAX_WRITE_SLOTS];
static mut WRITE_SIZE: [usize; MAX_WRITE_SLOTS] = [0; MAX_WRITE_SLOTS];

#[derive(Copy, Clone)]
enum FdKind {
    Free,
    Console,
    // Путь абсолютный, нормализованный через Zig
    File { path: [u8; MAX_PATH], path_len: usize, size: u32, offset: u32 },
    // pos — индекс следующей записи, которую вернёт getdents
    Dir  { path: [u8; MAX_PATH], path_len: usize, pos: usize },
    // size и pos хранятся отдельно по слоту, чтобы dup видел общую позицию
    Write { path: [u8; MAX_PATH], path_len: usize, slot: usize },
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

// у каждой задачи своя таблица дескрипторов
static mut TASK_FDS: [[Fd; MAX_FD]; crate::sched::runqueue::MAX_TASKS] =
    [[Fd { kind: FdKind::Free }; MAX_FD]; crate::sched::runqueue::MAX_TASKS];

unsafe fn fd_table(slot: usize) -> *mut [Fd; MAX_FD] {
    let base = core::ptr::addr_of_mut!(TASK_FDS) as *mut [Fd; MAX_FD];
    base.add(slot)
}

unsafe fn current_fds() -> *mut [Fd; MAX_FD] {
    fd_table(crate::sched::current_slot())
}

fn alloc_write_slot() -> Option<usize> {
    unsafe {
        for i in 0..MAX_WRITE_SLOTS {
            if WRITE_REF[i] == 0 {
                WRITE_REF[i] = 1;
                WRITE_POS[i] = 0;
                WRITE_SIZE[i] = 0;
                let bufs = &mut *core::ptr::addr_of_mut!(WRITE_BUFS);
                for b in bufs[i].iter_mut() { *b = 0; }
                return Some(i);
            }
        }
    }
    None
}

unsafe fn retain_fd_kind(kind: FdKind) {
    match kind {
        FdKind::PipeRead(pid) => PIPES[pid].readers += 1,
        FdKind::PipeWrite(pid) => PIPES[pid].writers += 1,
        FdKind::Write { slot, .. } => {
            if slot < MAX_WRITE_SLOTS {
                WRITE_REF[slot] = WRITE_REF[slot].saturating_add(1);
            }
        }
        _ => {}
    }
}

unsafe fn release_pipe(pid: usize, is_read: bool) {
    if pid >= MAX_PIPES { return; }
    if is_read {
        PIPES[pid].readers = PIPES[pid].readers.saturating_sub(1);
    } else {
        PIPES[pid].writers = PIPES[pid].writers.saturating_sub(1);
    }
    if PIPES[pid].readers == 0 && PIPES[pid].writers == 0 {
        PIPES[pid].active = false;
    }
}

unsafe fn close_fd_in(table: *mut [Fd; MAX_FD], fd: usize) -> u64 {
    if fd >= MAX_FD { return err(EBADF); }
    let kind = (*table)[fd].kind;
    let result = match kind {
        FdKind::Write { path, path_len, slot, .. } => {
            let mut res = 0;
            if slot < MAX_WRITE_SLOTS {
                WRITE_REF[slot] = WRITE_REF[slot].saturating_sub(1);
                if WRITE_REF[slot] == 0 {
                    let bufs = &*core::ptr::addr_of!(WRITE_BUFS);
                    let size = WRITE_SIZE[slot].min(WRITE_LIMIT);
                    let data = &bufs[slot][..size];
                    if !fs::write_file(0, &path[..path_len], data) {
                        res = u64::MAX;
                    }
                }
            }
            res
        }
        FdKind::PipeRead(pid) => {
            release_pipe(pid, true);
            0
        }
        FdKind::PipeWrite(pid) => {
            release_pipe(pid, false);
            0
        }
        _ => 0,
    };
    (*table)[fd].kind = if fd < 3 { FdKind::Console } else { FdKind::Free };
    result
}

pub fn init_task_fds_for_pid(pid: u64, inherit_from: Option<usize>) {
    if let Some(slot) = crate::sched::pid_to_slot(pid) {
        unsafe {
            let dst = fd_table(slot);
            for i in 0..MAX_FD {
                (*dst)[i].kind = if i < 3 { FdKind::Console } else { FdKind::Free };
            }
            if let Some(src_slot) = inherit_from {
                let src = fd_table(src_slot);
                for i in 0..MAX_FD {
                    let kind = (*src)[i].kind;
                    (*dst)[i].kind = kind;
                    retain_fd_kind(kind);
                }
            }
        }
    }
}

pub fn close_task_fds(slot: usize) {
    if slot >= crate::sched::runqueue::MAX_TASKS { return; }
    unsafe {
        let table = fd_table(slot);
        for fd in 0..MAX_FD {
            close_fd_in(table, fd);
            (*table)[fd].kind = FdKind::Free;
        }
    }
}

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

pub fn captured_user_regs() -> crate::sched::UserRegs {
    unsafe {
        crate::sched::UserRegs {
            rbx: USER_RBX, rbp: USER_RBP,
            r12: USER_R12, r13: USER_R13, r14: USER_R14, r15: USER_R15,
        }
    }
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
        "mov [rip + {user_r10}], r10",
        "mov [rip + {user_rsp}], rsp",
        "mov [rip + {user_rip}], rcx",
        "mov [rip + {user_rbx}], rbx",
        "mov [rip + {user_rbp}], rbp",
        "mov [rip + {user_r12}], r12",
        "mov [rip + {user_r13}], r13",
        "mov [rip + {user_r14}], r14",
        "mov [rip + {user_r15}], r15",
        "mov r10, rsp",
        "mov rsp, [rip + {kernel_rsp}]",
        "push r10",

        // user RIP/RFLAGS → на стек (для iretq)
        "push rcx",
        "push r11",

        // сохранить аргументы и caller-saved
        "push rdi", "push rsi", "push rdx",
        "push r8", "push r9",
        "push qword ptr [rip + {user_r10}]",

        // kernel DS/ES
        "push rax",
        "mov ax, 0x10",
        "mov ds, ax",
        "mov es, ax",
        "pop rax",

        // System V: (num=rdi, a1=rsi, a2=rdx, a3=rcx, a4=r8, a5=r9)
        // на вершине стека лежит исходный пользовательский r10, а не rsp
        "mov r9, r8",
        "mov r8, [rsp]",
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
        // user RSP лежит ниже на стеке, r10 трогать нельзя: компилятор
        // считает его живым через syscall
        "push r11",
        "push 0x23",
        "mov r11, [rsp + 16]",
        "push r11",
        "mov r11, [rsp + 16]",
        "push r11",
        "push 0x1B",
        "push rcx",
        "iretq",

        user_rsp   = sym USER_RSP,
        user_rip   = sym USER_RIP,
        user_r10   = sym USER_R10,
        user_rbx   = sym USER_RBX,
        user_rbp   = sym USER_RBP,
        user_r12   = sym USER_R12,
        user_r13   = sym USER_R13,
        user_r14   = sym USER_R14,
        user_r15   = sym USER_R15,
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

unsafe fn fd_alloc(table: *mut [Fd; MAX_FD]) -> Option<usize> {
    for i in 3..MAX_FD {
        if let FdKind::Free = (*table)[i].kind {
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
        b'-', b'=', b'\x08', b'\t',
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

// собирает абсолютный путь из текущего каталога и пользовательского аргумента.
unsafe fn absolute_path(input: &[u8], out: &mut [u8; MAX_PATH]) -> Option<usize> {
    if input.is_empty() || input.len() > MAX_PATH {
        return None;
    }
    if input[0] == b'/' {
        out[..input.len()].copy_from_slice(input);
        return Some(input.len());
    }
    let (_, cwd_path, cwd_len) = cwd_snapshot();
    if cwd_len == 0 || cwd_len > MAX_PATH {
        return None;
    }
    let mut len = cwd_len;
    out[..len].copy_from_slice(&cwd_path[..len]);
    if out[len - 1] != b'/' {
        if len >= MAX_PATH { return None; }
        out[len] = b'/';
        len += 1;
    }
    if len + input.len() > MAX_PATH {
        return None;
    }
    out[len..len + input.len()].copy_from_slice(input);
    Some(len + input.len())
}

// Открывает файл по уже скопированному пути (общий код CubeOS и Linux ABI)
unsafe fn open_path_bytes(flags: u64, path: &[u8]) -> u64 {
    if flags & (O_WRONLY | O_RDWR) != 0 {
        let r = open_for_write(flags, path);
        return if r == u64::MAX { err(ENOENT) } else { r };
    }
    let (cwd_cluster, cwd_path, cwd_len) = cwd_snapshot();
    let resolved = match fs::resolve(cwd_cluster, &cwd_path[..cwd_len], path) {
        Some(r) => r,
        None => return err(ENOENT),
    };
    let abs_len = resolved.path_len as usize;
    let stat = match fs::stat(0, &resolved.path[..abs_len]) {
        Some(s) => s,
        None => return err(ENOENT),
    };
    let table = current_fds();
    let fd = match fd_alloc(table) {
        Some(fd) => fd,
        None => return err(EMFILE),
    };
    if stat.is_dir != 0 {
        (*table)[fd].kind = FdKind::Dir { path: resolved.path, path_len: abs_len, pos: 0 };
    } else {
        if flags & O_DIRECTORY != 0 { return err(ENOTDIR); }
        (*table)[fd].kind = FdKind::File { path: resolved.path, path_len: abs_len, size: stat.size, offset: 0 };
    }
    fd as u64
}

// Opens a file for writing. O_CREAT creates it when missing; without O_TRUNC the existing contents are kept.
unsafe fn open_for_write(flags: u64, input: &[u8]) -> u64 {
    let mut abs = [0u8; MAX_PATH];
    let abs_len = match absolute_path(input, &mut abs) {
        Some(n) => n,
        None => return u64::MAX,
    };
    if fs::resolve(0, b"/", &abs[..abs_len]).is_none() {
        if flags & O_CREAT == 0 { return u64::MAX; }
        if !fs::write_file(0, &abs[..abs_len], &[]) { return u64::MAX; }
    }
    let resolved = match fs::resolve(0, b"/", &abs[..abs_len]) {
        Some(r) => r,
        None => return u64::MAX,
    };
    let abs_len = resolved.path_len as usize;
    let stat = match fs::stat(0, &resolved.path[..abs_len]) {
        Some(s) => s,
        None => return u64::MAX,
    };
    if stat.is_dir != 0 || stat.size as usize > WRITE_LIMIT { return u64::MAX; }
    let table = current_fds();
    let fd = match fd_alloc(table) {
        Some(fd) => fd,
        None => return u64::MAX,
    };
    let slot = match alloc_write_slot() {
        Some(s) => s,
        None => return u64::MAX,
    };

    let mut size = 0usize;
    if flags & O_TRUNC == 0 && stat.size > 0 {
        let write_bufs = &mut *core::ptr::addr_of_mut!(WRITE_BUFS);
        let buf = &mut write_bufs[slot][..stat.size as usize];
        match fs::read(0, &resolved.path[..abs_len], 0, buf) {
            Some(n) => size = n,
            None => {
                WRITE_REF[slot] = 0;
                return u64::MAX;
            }
        }
    }
    let pos = if flags & O_APPEND != 0 { size } else { 0 };
    unsafe {
        WRITE_POS[slot] = pos;
        WRITE_SIZE[slot] = size;
    }
    (*table)[fd].kind = FdKind::Write { path: resolved.path, path_len: abs_len, slot };
    fd as u64
}

// Copies user bytes into the fd's buffer at its position and advances the position.
unsafe fn write_file_fd(fd: usize, ptr: u64, len: u64) -> u64 {
    if fd >= MAX_FD || len == 0 || !user_range_ok(ptr, len as usize) { return u64::MAX; }
    let table = current_fds();
    let slot = match (*table)[fd].kind {
        FdKind::Write { slot, .. } => slot,
        _ => return u64::MAX,
    };
    if slot >= MAX_WRITE_SLOTS { return u64::MAX; }
    let (pos, size) = unsafe { (WRITE_POS[slot], WRITE_SIZE[slot]) };
    let n = len as usize;
    if pos + n > WRITE_LIMIT { return u64::MAX; }
    let src = core::slice::from_raw_parts(ptr as *const u8, n);
    let write_bufs = &mut *core::ptr::addr_of_mut!(WRITE_BUFS);
    write_bufs[slot][pos..pos + n].copy_from_slice(src);
    let new_pos = pos + n;
    if let FdKind::Write { .. } = (*table)[fd].kind {
        WRITE_POS[slot] = new_pos;
        WRITE_SIZE[slot] = size.max(new_pos);
    }
    n as u64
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
extern "C" fn cubeos_dispatch(num: u64, a1: u64, a2: u64, a3: u64, a4: u64, a5: u64) -> u64 {
    let _ = a5;
    match num {
        SYS_WRITE => {
            let fd = a1 as usize;
            if a3 == 0 { return 0; }
            if fd >= MAX_FD || a2 == 0 { return err(EBADF); }
            unsafe {
                let table = current_fds();
                let kind = (*table)[fd].kind;
                match kind {
                    FdKind::Console => {
                        if a3 > 0x10000 { return 0; }
                        let ptr = a2 as *const u8;
                        for i in 0..a3 as usize {
                            let byte = *ptr.add(i);
                            crate::serial::send_byte(byte);
                            crate::vesa_log::console_putc(byte);
                        }
                        a3
                    }
                    FdKind::Free if fd < 3 => {
                        if a3 > 0x10000 { return 0; }
                        let ptr = a2 as *const u8;
                        for i in 0..a3 as usize {
                            let byte = *ptr.add(i);
                            crate::serial::send_byte(byte);
                            crate::vesa_log::console_putc(byte);
                        }
                        a3
                    }
                    FdKind::Write { .. } => write_file_fd(fd, a2, a3),
                    FdKind::PipeWrite(pid) => {
                        if pid >= MAX_PIPES { return err(EBADF); }
                        let src = a2 as *const u8;
                        let want = a3 as usize;
                        loop {
                            let (readers, full) = {
                                let p = &PIPES[pid];
                                (p.readers, p.len >= PIPE_BUF_SIZE)
                            };
                            if readers == 0 {
                                return err(EPIPE);
                            }
                            if !full { break; }
                            crate::sched::tick();
                            core::arch::asm!("sti; hlt; cli");
                        }
                        let p = &mut PIPES[pid];
                        if p.readers == 0 { return err(EPIPE); }
                        let max = want.min(PIPE_BUF_SIZE - p.len);
                        for i in 0..max {
                            p.buf[p.tail] = *src.add(i);
                            p.tail = (p.tail + 1) % PIPE_BUF_SIZE;
                            p.len += 1;
                        }
                        max as u64
                    }
                    _ => err(EBADF),
                }
            }
        }
        SYS_READ => {
            let fd = a1 as usize;
            if a3 == 0 { return 0; }
            if a2 == 0 { return err(EFAULT); }
            if fd >= MAX_FD { return err(EBADF); }

            unsafe {
                let table = current_fds();
                let kind = (*table)[fd].kind;
                match kind {
                    FdKind::Console | FdKind::Free if fd < 3 || matches!(kind, FdKind::Console) => {
                        // stdin: клавиатура PS/2 и последовательный порт COM1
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
                                *buf.add(n) = ch;
                                // управляющие символы обрабатывает оболочка, иначе
                                // backspace из ядра стирает символ приглашения
                                if ch == b'\n' || ch == b'\t' || (ch >= 0x20 && ch != 0x7f) {
                                    crate::serial::send_byte(ch);
                                    crate::vesa_log::console_putc(ch);
                                }
                                n += 1;
                                if ch == b'\n' { break; }
                            } else if n == 0 {
                                core::arch::asm!("sti", "hlt", "cli");
                            } else {
                                break;
                            }
                        }
                        return n as u64;
                    }
                    _ => {}
                }

                if !user_range_ok(a2, a3 as usize) { return err(EFAULT); }
                match kind {
                    FdKind::File { path, path_len, size, offset } => {
                        let remaining = size.saturating_sub(offset) as usize;
                        let to_read = (a3 as usize).min(remaining);
                        if to_read == 0 { return 0; }
                        let out = core::slice::from_raw_parts_mut(a2 as *mut u8, to_read);
                        match fs::read(0, &path[..path_len], offset, out) {
                            Some(n) => {
                                if let FdKind::File { ref mut offset, .. } = (*table)[fd].kind {
                                    *offset += n as u32;
                                }
                                n as u64
                            }
                            None => err(ENOENT),
                        }
                    }
                    FdKind::Dir { .. } => err(EISDIR),
                    FdKind::PipeRead(pid) => {
                        if pid >= MAX_PIPES { return err(EBADF); }
                        loop {
                            let (len, writers) = {
                                let p = &PIPES[pid];
                                (p.len, p.writers)
                            };
                            if len > 0 || writers == 0 { break; }
                            crate::sched::tick();
                            core::arch::asm!("sti; hlt; cli");
                        }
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
                    FdKind::Free | FdKind::Console => err(EBADF),
                }
            }
        }
        SYS_OPEN => {
            // a1 = flags, a2 = path_ptr, a3 = path_len
            if a2 == 0 || a3 == 0 { return err(EFAULT); }
            let mut pathbuf = [0u8; MAX_PATH];
            let pathlen = match unsafe { copy_user_str(a2, a3, &mut pathbuf) } {
                Some(n) => n, None => return err(EFAULT),
            };
            unsafe { open_path_bytes(a1, &pathbuf[..pathlen]) }
        }
        SYS_CLOSE => {
            if a1 < MAX_FD as u64 {
                unsafe { return close_fd_in(current_fds(), a1 as usize); }
            }
            err(EBADF)
        }
        SYS_RENAME => {
            // a1 = ptr to "old\0new", a2 = total length (matches cube_syscall::rename)
            if a1 == 0 || a2 == 0 { return err(EFAULT); }
            let mut buf = [0u8; 512];
            let len = match unsafe { copy_user_str(a1, a2, &mut buf) } {
                Some(n) => n, None => return err(EFAULT),
            };
            let sep = match buf[..len].iter().position(|&b| b == 0) {
                Some(i) => i, None => return err(EINVAL),
            };
            let old = &buf[..sep];
            let new = &buf[sep + 1..len];
            unsafe {
                let mut old_abs = [0u8; MAX_PATH];
                let mut new_abs = [0u8; MAX_PATH];
                let old_len = match absolute_path(old, &mut old_abs) {
                    Some(n) => n,
                    None => return err(ENOENT),
                };
                let new_len = match absolute_path(new, &mut new_abs) {
                    Some(n) => n,
                    None => return err(ENOENT),
                };
                if fs::rename(0, &old_abs[..old_len], &new_abs[..new_len]) { 0 } else { err(ENOENT) }
            }
        }
        SYS_GETDENTS => {
            let fd = a1 as usize;
            if fd >= MAX_FD || !user_range_ok(a2, a3 as usize) { return err(EBADF); }
            unsafe {
                let table = current_fds();
                let (path, path_len, pos) = match (*table)[fd].kind {
                    FdKind::Dir { path, path_len, pos } => (path, path_len, pos),
                    _ => return err(EBADF),
                };
                let items = &mut *core::ptr::addr_of_mut!(DIR_ITEMS);
                let count = match fs::list(0, &path[..path_len], items) {
                    Some(n) => n,
                    None => return err(ENOENT),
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
                if let FdKind::Dir { ref mut pos, .. } = (*table)[fd].kind {
                    *pos = next;
                }
                written as u64
            }
        }
        SYS_GETCWD => {
            // a1 = buf_ptr, a2 = len (matches cube_syscall::getcwd)
            if !user_range_ok(a1, a2 as usize) { return err(EFAULT); }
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
            if a1 == 0 || a2 == 0 { return err(EFAULT); }
            let mut pathbuf = [0u8; MAX_PATH];
            let pathlen = match unsafe { copy_user_str(a1, a2, &mut pathbuf) } {
                Some(n) => n, None => return err(EFAULT),
            };
            unsafe {
                let (cwd_cluster, cwd_path, cwd_len) = cwd_snapshot();
                let resolved = match fs::resolve(cwd_cluster, &cwd_path[..cwd_len], &pathbuf[..pathlen]) {
                    Some(r) => r,
                    None => return err(ENOENT),
                };
                if resolved.is_dir == 0 { return err(ENOTDIR); }
                CWD_CLUSTER = resolved.cluster;
                let len = resolved.path_len as usize;
                // храним путь с ведущим слешем, getcwd должен возвращать абсолютный
                CWD_PATH[0] = b'/';
                for i in 0..len {
                    CWD_PATH[i + 1] = resolved.path[i];
                }
                CWD_PATH_LEN = len + 1;
                0
            }
        }
        SYS_MKDIR => {
            // a1 = path_ptr, a2 = len, a3 = mode
            if a1 == 0 || a2 == 0 { return err(EFAULT); }
            let mut pathbuf = [0u8; MAX_PATH];
            let pathlen = match unsafe { copy_user_str(a1, a2, &mut pathbuf) } {
                Some(n) => n, None => return err(EFAULT),
            };
            unsafe {
                let mut abs = [0u8; MAX_PATH];
                let abs_len = match absolute_path(&pathbuf[..pathlen], &mut abs) {
                    Some(n) => n,
                    None => return err(ENOENT),
                };
                if fs::stat(0, &abs[..abs_len]).is_some() {
                    return err(EEXIST);
                }
                if fs::mkdir(0, &abs[..abs_len]) { 0 } else { err(ENOENT) }
            }
        }
        SYS_UNLINK => {
            if a1 == 0 || a2 == 0 { return err(EFAULT); }
            let mut pathbuf = [0u8; MAX_PATH];
            let pathlen = match unsafe { copy_user_str(a1, a2, &mut pathbuf) } {
                Some(n) => n, None => return err(EFAULT),
            };
            unsafe {
                let mut abs = [0u8; MAX_PATH];
                let abs_len = match absolute_path(&pathbuf[..pathlen], &mut abs) {
                    Some(n) => n,
                    None => return err(ENOENT),
                };
                // unlink removes only files; directories go through rmdir
                if let Some(st) = fs::stat(0, &abs[..abs_len]) {
                    if st.is_dir != 0 { return err(EISDIR); }
                }
                if fs::unlink(0, &abs[..abs_len]) { 0 } else { err(ENOENT) }
            }
        }
        SYS_RMDIR => {
            if a1 == 0 || a2 == 0 { return err(EFAULT); }
            let mut pathbuf = [0u8; MAX_PATH];
            let pathlen = match unsafe { copy_user_str(a1, a2, &mut pathbuf) } {
                Some(n) => n, None => return err(EFAULT),
            };
            unsafe {
                let mut abs = [0u8; MAX_PATH];
                let abs_len = match absolute_path(&pathbuf[..pathlen], &mut abs) {
                    Some(n) => n,
                    None => return err(ENOENT),
                };
                let st = match fs::stat(0, &abs[..abs_len]) {
                    Some(s) => s,
                    None => return err(ENOENT),
                };
                if st.is_dir == 0 { return err(ENOTDIR); }
                if fs::rmdir(0, &abs[..abs_len], false) { 0 } else { err(ENOTEMPTY) }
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
                let table = current_fds();
                match (*table)[fd].kind {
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
                        (*table)[fd].kind = FdKind::File { path, path_len, size, offset: next };
                        next as u64
                    }
                    FdKind::Dir { .. } | FdKind::Write { .. } => err(EINVAL),
                    FdKind::PipeRead(_) | FdKind::PipeWrite(_) | FdKind::Console => err(ESPIPE),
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
            let tr = |kind: FdKind, fd: usize| -> Result<KernelStat, u64> {
                Ok(match kind {
                    FdKind::Console | FdKind::Free if fd < 3 => KernelStat {
                        st_dev: 0, st_ino: fd as u64, st_mode: S_IFCHR | 0o666,
                        st_nlink: 1, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: 0,
                        st_blksize: 4096, st_blocks: 0, st_atime: 0, st_mtime: 0, st_ctime: 0,
                    },
                    FdKind::Console => KernelStat {
                        st_dev: 0, st_ino: fd as u64, st_mode: S_IFCHR | 0o666,
                        st_nlink: 1, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: 0,
                        st_blksize: 4096, st_blocks: 0, st_atime: 0, st_mtime: 0, st_ctime: 0,
                    },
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
                    FdKind::Write { slot, .. } => {
                        let size = if slot < MAX_WRITE_SLOTS { unsafe { WRITE_SIZE[slot] } } else { 0 } as u64;
                        KernelStat {
                            st_dev: 1, st_ino: fd as u64, st_mode: S_IFREG | 0o644,
                            st_nlink: 1, st_uid: 0, st_gid: 0, st_rdev: 0,
                            st_size: size,
                            st_blksize: 4096, st_blocks: (size + 511) / 512, st_atime: 0, st_mtime: 0, st_ctime: 0,
                        }
                    },
                    FdKind::PipeRead(pid) | FdKind::PipeWrite(pid) => KernelStat {
                        st_dev: 0, st_ino: pid as u64, st_mode: 0o010600,
                        st_nlink: 1, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: 0,
                        st_blksize: 4096, st_blocks: 0, st_atime: 0, st_mtime: 0, st_ctime: 0,
                    },
                    FdKind::Free => return Err(err(EBADF)),
                })
            };
            let st = match unsafe { tr((*current_fds())[fd].kind, fd) } {
                Ok(st) => st,
                Err(e) => return e,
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
                let table = current_fds();
                if let FdKind::Free = (*table)[fd].kind {
                    return err(EBADF);
                }
                match cmd {
                    F_DUPFD => {
                        let start = arg.max(3);
                        for i in start..MAX_FD {
                            if let FdKind::Free = (*table)[i].kind {
                                let kind = (*table)[fd].kind;
                                (*table)[i].kind = kind;
                                retain_fd_kind(kind);
                                return i as u64;
                            }
                        }
                        err(EMFILE)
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
                let table = current_fds();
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
                let rfd = match fd_alloc(table) {
                    Some(f) => f,
                    None => {
                        PIPES[pid].active = false;
                        return err(EMFILE);
                    }
                };
                (*table)[rfd].kind = FdKind::PipeRead(pid);
                let wfd = match fd_alloc(table) {
                    Some(f) => f,
                    None => {
                        (*table)[rfd].kind = FdKind::Free;
                        PIPES[pid].active = false;
                        return err(EMFILE);
                    }
                };
                (*table)[wfd].kind = FdKind::PipeWrite(pid);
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
                let table = current_fds();
                if let FdKind::Free = (*table)[oldfd].kind {
                    return err(EBADF);
                }
                let newfd = match fd_alloc(table) {
                    Some(f) => f,
                    None => return err(EMFILE),
                };
                let kind = (*table)[oldfd].kind;
                (*table)[newfd].kind = kind;
                retain_fd_kind(kind);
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
                let table = current_fds();
                if let FdKind::Free = (*table)[oldfd].kind {
                    return err(EBADF);
                }
                if oldfd == newfd {
                    return newfd as u64;
                }
                close_fd_in(table, newfd);
                let kind = (*table)[oldfd].kind;
                (*table)[newfd].kind = kind;
                retain_fd_kind(kind);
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
                None => {
                    crate::vmm::destroy_pml4(child_pml4);
                    return err(ENOMEM);
                }
            };
            let kstack = crate::memory::PHYS_MAP_BASE + kframe.start_address().as_u64();
            let parent_slot = crate::sched::current_slot();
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
                    Some(pid) => {
                        init_task_fds_for_pid(pid, Some(parent_slot));
                        crate::sched::inherit_user_state(pid, parent_slot);
                        crate::sched::set_task_regs(pid, captured_user_regs());
                        pid
                    }
                    None => {
                        crate::memory::deallocate_frame(kframe);
                        crate::vmm::destroy_pml4(child_pml4);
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
            let parent_slot = crate::sched::current_slot();
            match crate::sched::spawn_user(
                cr3,
                child_rip,
                child_rsp,
                kstack,
                1,
                crate::sched::Qos::Interactive,
                b"thread",
            ) {
                Some(pid) => {
                    init_task_fds_for_pid(pid, Some(parent_slot));
                    crate::sched::inherit_user_state(pid, parent_slot);
                    crate::sched::set_task_regs(pid, captured_user_regs());
                    pid
                }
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
            let (cwd_cluster, cwd_path, cwd_len) = unsafe { cwd_snapshot() };
            let resolved = match crate::fs::resolve(cwd_cluster, &cwd_path[..cwd_len], &pathbuf[..pathlen]) {
                Some(r) => r,
                None => return err(ENOENT),
            };
            let abs_len = resolved.path_len as usize;
            let program_buf = unsafe { &mut crate::loader::PROGRAM_BUF.0 };
            let size = match crate::fs::read(0, &resolved.path[..abs_len], 0, program_buf) {
                Some(n) => n,
                None => return err(ENOENT),
            };
            if size < 4 || program_buf[0..4] != [0x7F, b'E', b'L', b'F'] {
                return err(ENOEXEC);
            }
            let mut arg_buf = [[0u8; MAX_PATH]; 32];
            let mut arg_len = [0usize; 32];
            let mut argc = 0usize;
            if a3 != 0 {
                // a3 = указатель на массив указателей argv, завершённый NULL
                for i in 0..32 {
                    let slot = a3 + (i * 8) as u64;
                    if !is_user_address(slot) { break; }
                    let p = unsafe { *(slot as *const u64) };
                    if p == 0 { break; }
                    let l = match unsafe { user_cstr(p, &mut arg_buf[i]) } {
                        Some(l) => l,
                        None => return err(EFAULT),
                    };
                    arg_len[i] = l;
                    argc = i + 1;
                }
            }
            let mut args: [&[u8]; 32] = [b""; 32];
            if argc == 0 {
                args[0] = &pathbuf[..pathlen];
                argc = 1;
            } else {
                for i in 0..argc {
                    args[i] = &arg_buf[i][..arg_len[i]];
                }
            }
            let (cr3, entry, rsp, linux) = match crate::loader::load_exec_image(
                &program_buf[..size], path_str, &args[..argc], &[],
            ) {
                Some(v) => v,
                None => return err(ENOEXEC),
            };
            crate::sched::set_current_linux_abi(linux);
            crate::sched::replace_current_user(cr3, entry, rsp, 0);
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
            // a1: указатель на "path\0arg\0...", a2: общая длина
            if a1 == 0 || a2 < 2 || a2 > 512 || !user_range_ok(a1, a2 as usize) {
                return err(EFAULT);
            }
            let mut path_buf = [0u8; 512];
            let len = match unsafe { copy_user_str(a1, a2, &mut path_buf) } {
                Some(n) => n,
                None => return err(EFAULT),
            };
            let mut ranges = [(0usize, 0usize); 32];
            let mut argc = 0usize;
            let mut seg_start = 0usize;
            let mut i = 0usize;
            while i < len && argc < 32 {
                if path_buf[i] == 0 {
                    ranges[argc] = (seg_start, i);
                    argc += 1;
                    seg_start = i + 1;
                }
                i += 1;
            }
            if argc == 0 || ranges[0].0 == ranges[0].1 {
                return err(ENOENT);
            }
            let path_bytes = &path_buf[ranges[0].0..ranges[0].1];
            let path = match core::str::from_utf8(path_bytes) {
                Ok(s) => s,
                Err(_) => return err(EINVAL),
            };
            let (cwd_cluster, cwd_path, cwd_len) = unsafe { cwd_snapshot() };
            let resolved = match crate::fs::resolve(cwd_cluster, &cwd_path[..cwd_len], path_bytes) {
                Some(r) => r,
                None => return err(ENOENT),
            };
            let abs_len = resolved.path_len as usize;
            let resolved_path = match core::str::from_utf8(&resolved.path[..abs_len]) {
                Ok(s) => s,
                Err(_) => return err(EINVAL),
            };
            let program_buf = unsafe { &mut crate::loader::PROGRAM_BUF.0 };
            let size = match crate::fs::read(0, &resolved.path[..abs_len], 0, program_buf) {
                Some(n) => n,
                None => return err(ENOENT),
            };
            if size < 4 || program_buf[0..4] != [0x7F, b'E', b'L', b'F'] {
                return err(ENOEXEC);
            }
            let mut args: [&[u8]; 32] = [b""; 32];
            let mut child_argc = 0usize;
            if argc > 1 {
                for k in 1..argc {
                    args[child_argc] = &path_buf[ranges[k].0..ranges[k].1];
                    child_argc += 1;
                }
            } else {
                args[0] = &path_buf[ranges[0].0..ranges[0].1];
                child_argc = 1;
            }
            let mut aspace = match crate::vmm::AddressSpace::new() {
                Some(a) => a,
                None => {
                    crate::serial::send_string("[SYSCALL] EXEC: failed to create AddressSpace\n");
                    return err(ENOMEM);
                }
            };
            let parent_slot = crate::sched::current_slot();
            match crate::loader::spawn_program_args(
                &mut aspace,
                &program_buf[..size],
                resolved_path,
                crate::sched::Qos::Interactive,
                &args[..child_argc],
                Some(parent_slot),
            ) {
                Some(pid) => {
                    crate::serial::send_string("[SYSCALL] EXEC: launched ");
                    crate::serial::send_string(path);
                    crate::serial::send_string(" as pid=");
                    print_u64(pid);
                    crate::serial::send_string("\n");
                    pid
                }
                None => {
                    crate::vmm::destroy_pml4(aspace.pml4_phys());
                    err(ENOEXEC)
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


// === Совместимость с Linux x86_64 syscall ABI (для glibc/busybox) ===

#[repr(C)]
#[derive(Copy, Clone)]
struct LinuxStat {
    st_dev: u64,
    st_ino: u64,
    st_nlink: u64,
    st_mode: u32,
    st_uid: u32,
    st_gid: u32,
    __pad0: u32,
    st_rdev: u64,
    st_size: i64,
    st_blksize: i64,
    st_blocks: i64,
    st_atime: i64,
    st_atime_nsec: i64,
    st_mtime: i64,
    st_mtime_nsec: i64,
    st_ctime: i64,
    st_ctime_nsec: i64,
    __unused: [i64; 3],
}

fn linux_stat_from_kernel(k: &KernelStat) -> LinuxStat {
    LinuxStat {
        st_dev: k.st_dev,
        st_ino: k.st_ino,
        st_nlink: k.st_nlink as u64,
        st_mode: k.st_mode,
        st_uid: k.st_uid,
        st_gid: k.st_gid,
        __pad0: 0,
        st_rdev: k.st_rdev,
        st_size: k.st_size as i64,
        st_blksize: k.st_blksize as i64,
        st_blocks: k.st_blocks as i64,
        st_atime: k.st_atime,
        st_atime_nsec: 0,
        st_mtime: k.st_mtime,
        st_mtime_nsec: 0,
        st_ctime: k.st_ctime,
        st_ctime_nsec: 0,
        __unused: [0; 3],
    }
}

unsafe fn user_cstr(ptr: u64, out: &mut [u8]) -> Option<usize> {
    if ptr == 0 || !is_user_address(ptr) {
        return None;
    }
    for i in 0..out.len() {
        let addr = ptr.wrapping_add(i as u64);
        if !is_user_address(addr) {
            return None;
        }
        let b = *(addr as *const u8);
        if b == 0 {
            return Some(i);
        }
        out[i] = b;
    }
    None
}

unsafe fn copy_user_bytes(ptr: u64, out: &mut [u8]) -> Option<()> {
    if out.is_empty() {
        return Some(());
    }
    if !user_range_ok(ptr, out.len()) {
        return None;
    }
    let src = ptr as *const u8;
    for i in 0..out.len() {
        out[i] = *src.add(i);
    }
    Some(())
}

unsafe fn write_user_bytes_u64(ptr: u64, data: &[u8]) -> bool {
    if data.is_empty() {
        return true;
    }
    if !user_range_ok(ptr, data.len()) {
        return false;
    }
    let dst = ptr as *mut u8;
    for i in 0..data.len() {
        *dst.add(i) = data[i];
    }
    true
}

unsafe fn write_linux_stat(ptr: u64, k: &KernelStat) -> u64 {
    let st = linux_stat_from_kernel(k);
    let bytes = core::slice::from_raw_parts(&st as *const LinuxStat as *const u8, core::mem::size_of::<LinuxStat>());
    if !write_user_bytes_u64(ptr, bytes) {
        return err(EFAULT);
    }
    0
}

unsafe fn kernel_stat_fd(fd: usize) -> Result<KernelStat, u64> {
    if fd >= MAX_FD {
        return Err(err(EBADF));
    }
    let table = current_fds();
    let kind = (*table)[fd].kind;
    let console_stat = |ino: usize| KernelStat {
        st_dev: 0, st_ino: ino as u64, st_mode: S_IFCHR | 0o666,
        st_nlink: 1, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: 0,
        st_blksize: 4096, st_blocks: 0, st_atime: 0, st_mtime: 0, st_ctime: 0,
    };
    Ok(match kind {
        FdKind::Console | FdKind::Free if fd < 3 => console_stat(fd),
        FdKind::Console => console_stat(fd),
        FdKind::File { size, .. } => KernelStat {
            st_dev: 1, st_ino: fd as u64, st_mode: S_IFREG | 0o644,
            st_nlink: 1, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: size as u64,
            st_blksize: 4096, st_blocks: ((size as u64) + 511) / 512,
            st_atime: 0, st_mtime: 0, st_ctime: 0,
        },
        FdKind::Dir { .. } => KernelStat {
            st_dev: 1, st_ino: fd as u64, st_mode: S_IFDIR | 0o755,
            st_nlink: 2, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: 0,
            st_blksize: 4096, st_blocks: 0, st_atime: 0, st_mtime: 0, st_ctime: 0,
        },
        FdKind::Write { slot, .. } => {
            let size = if slot < MAX_WRITE_SLOTS { WRITE_SIZE[slot] } else { 0 } as u64;
            KernelStat {
                st_dev: 1, st_ino: fd as u64, st_mode: S_IFREG | 0o644,
                st_nlink: 1, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: size,
                st_blksize: 4096, st_blocks: (size + 511) / 512,
                st_atime: 0, st_mtime: 0, st_ctime: 0,
            }
        }
        FdKind::PipeRead(pid) | FdKind::PipeWrite(pid) => KernelStat {
            st_dev: 0, st_ino: pid as u64, st_mode: 0o010600,
            st_nlink: 1, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: 0,
            st_blksize: 4096, st_blocks: 0, st_atime: 0, st_mtime: 0, st_ctime: 0,
        },
        FdKind::Free => return Err(err(EBADF)),
    })
}

unsafe fn kernel_stat_path(path: &[u8]) -> Result<KernelStat, u64> {
    let (cwd_cluster, cwd_path, cwd_len) = cwd_snapshot();
    let resolved = fs::resolve(cwd_cluster, &cwd_path[..cwd_len], path).ok_or(err(ENOENT))?;
    let abs_len = resolved.path_len as usize;
    let info = fs::stat(0, &resolved.path[..abs_len]).ok_or(err(ENOENT))?;
    Ok(if info.is_dir != 0 {
        KernelStat {
            st_dev: 1, st_ino: 1, st_mode: S_IFDIR | 0o755,
            st_nlink: 2, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: 0,
            st_blksize: 4096, st_blocks: 0, st_atime: 0, st_mtime: 0, st_ctime: 0,
        }
    } else {
        KernelStat {
            st_dev: 1, st_ino: 1, st_mode: S_IFREG | 0o644,
            st_nlink: 1, st_uid: 0, st_gid: 0, st_rdev: 0, st_size: info.size as u64,
            st_blksize: 4096, st_blocks: ((info.size as u64) + 511) / 512,
            st_atime: 0, st_mtime: 0, st_ctime: 0,
        }
    })
}

fn linux_stat_path(path_ptr: u64, out: u64) -> u64 {
    let mut buf = [0u8; MAX_PATH];
    let len = match unsafe { user_cstr(path_ptr, &mut buf) } {
        Some(l) => l,
        None => return err(EFAULT),
    };
    if len == 0 || !is_user_address(out) {
        return err(ENOENT);
    }
    match unsafe { kernel_stat_path(&buf[..len]) } {
        Ok(k) => unsafe { write_linux_stat(out, &k) },
        Err(e) => e,
    }
}

fn linux_fstat_fd(fd: u64, out: u64) -> u64 {
    if !is_user_address(out) {
        return err(EFAULT);
    }
    match unsafe { kernel_stat_fd(fd as usize) } {
        Ok(k) => unsafe { write_linux_stat(out, &k) },
        Err(e) => e,
    }
}

/// Копирует dirfd-относительный путь в абсолютный вид; для AT_FDCWD возвращает исходный путь.
unsafe fn resolve_dirfd_path(dirfd: i64, path: &[u8], out: &mut [u8; MAX_PATH]) -> Option<usize> {
    if path.first() == Some(&b'/') || dirfd == -100 {
        if path.len() > MAX_PATH { return None; }
        out[..path.len()].copy_from_slice(path);
        return Some(path.len());
    }
    if dirfd < 0 || dirfd as usize >= MAX_FD { return None; }
    let table = current_fds();
    let (base, base_len) = match (*table)[dirfd as usize].kind {
        FdKind::Dir { path, path_len, .. } => (path, path_len),
        _ => return None,
    };
    let mut len = base_len;
    if len == 0 || len >= MAX_PATH { return None; }
    out[..len].copy_from_slice(&base[..len]);
    if out[len - 1] != b'/' {
        if len + 1 >= MAX_PATH { return None; }
        out[len] = b'/';
        len += 1;
    }
    if len + path.len() >= MAX_PATH { return None; }
    out[len..len + path.len()].copy_from_slice(path);
    Some(len + path.len())
}

fn linux_openat(dirfd: i64, path_ptr: u64, flags: u64) -> u64 {
    let mut pbuf = [0u8; MAX_PATH];
    let plen = match unsafe { user_cstr(path_ptr, &mut pbuf) } {
        Some(l) => l,
        None => return err(EFAULT),
    };
    if plen == 0 {
        return err(ENOENT);
    }
    let mut abs = [0u8; MAX_PATH];
    let abs_len = match unsafe { resolve_dirfd_path(dirfd, &pbuf[..plen], &mut abs) } {
        Some(n) => n,
        None => return err(ENOENT),
    };
    unsafe { open_path_bytes(flags, &abs[..abs_len]) }
}

fn linux_ioctl(fd: u64, req: u64, arg: u64) -> u64 {
    let fd = fd as usize;
    if fd >= MAX_FD {
        return err(EBADF);
    }
    unsafe {
        let table = current_fds();
        if let FdKind::Free = (*table)[fd].kind {
            if fd >= 3 { return err(EBADF); }
        }
    }
    match req {
        0x5401 => {
            // TCGETS: терминал для интерактивного шелла
            // ядро отдаёт termios в 36-байтовом формате NCCS=19, без скоростей
            let mut t = [0u8; 36];
            t[0..4].copy_from_slice(&(0x100u32 | 0x400u32).to_le_bytes());
            t[4..8].copy_from_slice(&(0x1u32 | 0x4u32).to_le_bytes());
            t[8..12].copy_from_slice(&(0xfu32 | 0x30u32 | 0x80u32).to_le_bytes());
            t[12..16].copy_from_slice(&(0x1u32 | 0x2u32 | 0x8u32 | 0x8000u32).to_le_bytes());
            t[16] = 0;
            t[17 + 0] = 3;    // VINTR
            t[17 + 1] = 28;   // VQUIT
            t[17 + 2] = 127;  // VERASE
            t[17 + 3] = 21;   // VKILL
            t[17 + 4] = 4;    // VEOF
            t[17 + 5] = 0;    // VTIME
            t[17 + 6] = 1;    // VMIN
            if !unsafe { write_user_bytes_u64(arg, &t) } { return err(EFAULT); }
            0
        }
        0x5402 | 0x5403 | 0x5404 => 0,
        0x5413 => {
            let ws = [25u16, 80, 0, 0];
            let mut b = [0u8; 8];
            for i in 0..4 { b[i * 2..i * 2 + 2].copy_from_slice(&ws[i].to_le_bytes()); }
            if !unsafe { write_user_bytes_u64(arg, &b) } { return err(EFAULT); }
            0
        }
        0x5414 => 0,
        0x540f => {
            let pid = crate::sched::current_pid() as u32;
            if !unsafe { write_user_bytes_u64(arg, &pid.to_le_bytes()) } { return err(EFAULT); }
            0
        }
        0x5410 => 0,
        0x541b => {
            if !unsafe { write_user_bytes_u64(arg, &0u32.to_le_bytes()) } { return err(EFAULT); }
            0
        }
        _ => err(ENOTTY),
    }
}

fn linux_poll(fds: u64, nfds: u64, timeout: i64) -> u64 {
    let n = nfds as usize;
    if n > 64 {
        return err(EINVAL);
    }
    let mut ready = 0usize;
    for i in 0..n {
        let ent = fds + (i * 8) as u64;
        if !unsafe { user_range_ok(ent, 8) } {
            return err(EFAULT);
        }
        unsafe {
            let fd = *(ent as *const i32);
            let events = *((ent + 4) as *const i16);
            let mut revents: i16 = 0;
            if fd >= 0 {
                let fd = fd as usize;
                if fd >= MAX_FD {
                    revents = 0x20; // POLLNVAL
                } else {
                    let table = current_fds();
                    match (*table)[fd].kind {
                        FdKind::Console | FdKind::Free if fd < 3 => {
                            revents = events & (0x1 | 0x4);
                        }
                        FdKind::Console | FdKind::File { .. } | FdKind::Dir { .. } | FdKind::Write { .. } => {
                            revents = events & (0x1 | 0x4);
                        }
                        FdKind::PipeRead(pid) => {
                            if pid < MAX_PIPES {
                                let p = &PIPES[pid];
                                if p.len > 0 { revents |= 0x1; }
                                if p.writers == 0 { revents |= 0x10; }
                            }
                        }
                        FdKind::PipeWrite(pid) => {
                            if pid < MAX_PIPES {
                                let p = &PIPES[pid];
                                if p.readers == 0 { revents |= 0x20; }
                                else { revents |= events & 0x4; }
                            }
                        }
                        FdKind::Free => revents = 0x20,
                    }
                }
            }
            *((ent + 6) as *mut i16) = revents;
            if revents != 0 { ready += 1; }
        }
    }
    if ready == 0 && timeout > 0 {
        let ticks = ((timeout as u64) + 9) / 10;
        for _ in 0..ticks {
            unsafe { asm!("sti; hlt; cli"); }
        }
    }
    ready as u64
}

fn linux_readv(fd: u64, iov: u64, iovcnt: u64) -> u64 {
    if iovcnt > 64 {
        return err(EINVAL);
    }
    let mut total = 0u64;
    for i in 0..iovcnt {
        let ent = iov + i * 16;
        if !unsafe { user_range_ok(ent, 16) } {
            return err(EFAULT);
        }
        let (base, len) = unsafe {
            (*(ent as *const u64), *((ent + 8) as *const u64))
        };
        if len == 0 { continue; }
        let r = cubeos_dispatch(SYS_READ, fd, base, len, 0, 0);
        if (r as i64) < 0 { return if total > 0 { total } else { r }; }
        total += r;
        if r < len { break; }
    }
    total
}

fn linux_writev(fd: u64, iov: u64, iovcnt: u64) -> u64 {
    if iovcnt > 64 {
        return err(EINVAL);
    }
    let mut total = 0u64;
    for i in 0..iovcnt {
        let ent = iov + i * 16;
        if !unsafe { user_range_ok(ent, 16) } {
            return err(EFAULT);
        }
        let (base, len) = unsafe {
            (*(ent as *const u64), *((ent + 8) as *const u64))
        };
        if len == 0 { continue; }
        let r = cubeos_dispatch(SYS_WRITE, fd, base, len, 0, 0);
        if (r as i64) < 0 { return if total > 0 { total } else { r }; }
        total += r;
        if r < len { break; }
    }
    total
}

fn linux_pread64(fd: u64, buf: u64, count: u64, offset: u64) -> u64 {
    if count == 0 { return 0; }
    if !unsafe { user_range_ok(buf, count as usize) } { return err(EFAULT); }
    let fd = fd as usize;
    if fd >= MAX_FD { return err(EBADF); }
    unsafe {
        let table = current_fds();
        match (*table)[fd].kind {
            FdKind::File { path, path_len, size, .. } => {
                if offset >= size as u64 { return 0; }
                let avail = (size as u64 - offset) as usize;
                let want = (count as usize).min(avail);
                let out = core::slice::from_raw_parts_mut(buf as *mut u8, want);
                match fs::read(0, &path[..path_len], offset as u32, out) {
                    Some(n) => n as u64,
                    None => err(ENOENT),
                }
            }
            FdKind::PipeRead(_) | FdKind::PipeWrite(_) | FdKind::Console => err(ESPIPE),
            _ => err(EINVAL),
        }
    }
}

fn linux_pwrite64(fd: u64, buf: u64, count: u64, offset: u64) -> u64 {
    if count == 0 { return 0; }
    if !unsafe { user_range_ok(buf, count as usize) } { return err(EFAULT); }
    let fd = fd as usize;
    if fd >= MAX_FD { return err(EBADF); }
    unsafe {
        let table = current_fds();
        let slot = match (*table)[fd].kind {
            FdKind::Write { slot, .. } => slot,
            _ => return err(EBADF),
        };
        if slot >= MAX_WRITE_SLOTS { return err(EBADF); }
        let old_pos = WRITE_POS[slot];
        WRITE_POS[slot] = offset as usize;
        let r = write_file_fd(fd, buf, count);
        WRITE_POS[slot] = old_pos;
        if r == u64::MAX { err(ENOSPC) } else { r }
    }
}

fn linux_write_uname(ptr: u64) -> u64 {
    let mut buf = [0u8; 6 * 65];
    let fields: [&[u8]; 6] = [b"Linux", b"cubeos", b"6.1.0", b"#1 CubeOS", b"x86_64", b"(none)"];
    for (i, f) in fields.iter().enumerate() {
        let start = i * 65;
        let n = f.len().min(64);
        buf[start..start + n].copy_from_slice(&f[..n]);
    }
    if !unsafe { write_user_bytes_u64(ptr, &buf) } { return err(EFAULT); }
    0
}

fn linux_getrandom(ptr: u64, len: u64, _flags: u64) -> u64 {
    if len == 0 { return 0; }
    if !unsafe { user_range_ok(ptr, len as usize) } { return err(EFAULT); }
    unsafe {
        let mut state = crate::idt::TICKS.load(core::sync::atomic::Ordering::Relaxed)
            ^ (crate::sched::current_pid().wrapping_mul(0x9E37_79B9_7F4A_7C15))
            ^ (ptr.wrapping_mul(0xBF58_476D_1CE4_E5B9) | 1);
        let dst = ptr as *mut u8;
        for i in 0..len as usize {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *dst.add(i) = (state & 0xFF) as u8;
        }
    }
    len
}

fn linux_prlimit(a2: u64, a3: u64, a4: u64) -> u64 {
    let resource = a2;
    let (cur, max) = match resource {
        3 => (8u64 * 1024 * 1024, 8u64 * 1024 * 1024), // RLIMIT_STACK
        7 => (1024u64, 1024u64),                      // RLIMIT_NOFILE
        _ => (u64::MAX, u64::MAX),
    };
    // новое ограничение игнорируем, старым делимся с glibc
    let _ = a3;
    if a4 != 0 {
        let mut b = [0u8; 16];
        b[0..8].copy_from_slice(&cur.to_le_bytes());
        b[8..16].copy_from_slice(&max.to_le_bytes());
        if !unsafe { write_user_bytes_u64(a4, &b) } { return err(EFAULT); }
    }
    0
}

fn linux_getrlimit(resource: u64, out: u64) -> u64 {
    linux_prlimit(resource, 0, out)
}

fn linux_gettimeofday(tv: u64, _tz: u64) -> u64 {
    let ticks = crate::idt::TICKS.load(core::sync::atomic::Ordering::Relaxed);
    let sec = (ticks / 100) as i64;
    let usec = ((ticks % 100) * 10_000) as i64;
    if tv != 0 {
        let mut b = [0u8; 16];
        b[0..8].copy_from_slice(&sec.to_le_bytes());
        b[8..16].copy_from_slice(&usec.to_le_bytes());
        if !unsafe { write_user_bytes_u64(tv, &b) } { return err(EFAULT); }
    }
    0
}

fn linux_arch_prctl(code: u64, addr: u64) -> u64 {
    match code {
        0x1001 => 0, // ARCH_SET_GS игнорируем
        0x1002 => {
            crate::sched::set_current_fs_base(addr);
            0
        }
        0x1003 => {
            let cur = crate::sched::current_fs_base();
            if !unsafe { write_user_bytes_u64(addr, &cur.to_le_bytes()) } { return err(EFAULT); }
            0
        }
        0x1004 => {
            if !unsafe { write_user_bytes_u64(addr, &0u64.to_le_bytes()) } { return err(EFAULT); }
            0
        }
        _ => err(EINVAL),
    }
}

fn linux_clone(flags: u64, child_stack: u64, parent_tid: u64, child_tid: u64, tls: u64) -> u64 {
    const CLONE_VM: u64 = 0x100;
    const CLONE_PARENT_SETTID: u64 = 0x0010_0000;
    const CLONE_CHILD_SETTID: u64 = 0x0100_0000;
    if flags & CLONE_VM == 0 {
        let pid = cubeos_dispatch(SYS_FORK, 0, 0, 0, 0, 0);
        if (pid as i64) > 0 {
            unsafe {
                if flags & CLONE_PARENT_SETTID != 0 && is_user_address(parent_tid) {
                    *(parent_tid as *mut u32) = pid as u32;
                }
                if flags & CLONE_CHILD_SETTID != 0 && is_user_address(child_tid) {
                    *(child_tid as *mut u32) = pid as u32;
                }
            }
        }
        return pid;
    }
    let child_rsp = if child_stack != 0 { child_stack } else { unsafe { USER_RSP } };
    if child_rsp == 0 || !is_user_address(child_rsp) {
        return err(EINVAL);
    }
    let kframe = match crate::memory::allocate_frame() {
        Some(f) => f,
        None => return err(ENOMEM),
    };
    let kstack = crate::memory::PHYS_MAP_BASE + kframe.start_address().as_u64();
    let parent_slot = crate::sched::current_slot();
    let cr3 = crate::sched::current_cr3();
    unsafe {
        match crate::sched::spawn_user(
            cr3, USER_RIP, child_rsp, kstack, 1, crate::sched::Qos::Interactive, b"thread",
        ) {
            Some(pid) => {
                init_task_fds_for_pid(pid, Some(parent_slot));
                crate::sched::inherit_user_state(pid, parent_slot);
                crate::sched::set_task_regs(pid, captured_user_regs());
                if tls != 0 {
                    crate::sched::set_task_fs_base(pid, tls);
                }
                if flags & CLONE_PARENT_SETTID != 0 && is_user_address(parent_tid) {
                    *(parent_tid as *mut u32) = pid as u32;
                }
                if flags & CLONE_CHILD_SETTID != 0 && is_user_address(child_tid) {
                    *(child_tid as *mut u32) = pid as u32;
                }
                pid
            }
            None => {
                crate::memory::deallocate_frame(kframe);
                err(EAGAIN)
            }
        }
    }
}

fn linux_execve(path_ptr: u64, argv_ptr: u64, envp_ptr: u64) -> u64 {
    let mut pbuf = [0u8; MAX_PATH];
    let plen = match unsafe { user_cstr(path_ptr, &mut pbuf) } {
        Some(l) if l > 0 => l,
        _ => return err(EFAULT),
    };
    let mut arg_buf = [[0u8; MAX_PATH]; 32];
    let mut arg_len = [0usize; 32];
    let mut argc = 0usize;
    if argv_ptr != 0 {
        for i in 0..32 {
            let slot = argv_ptr + (i * 8) as u64;
            if !unsafe { user_range_ok(slot, 8) } { return err(EFAULT); }
            let p = unsafe { *(slot as *const u64) };
            if p == 0 { break; }
            let l = match unsafe { user_cstr(p, &mut arg_buf[i]) } {
                Some(l) => l,
                None => return err(EFAULT),
            };
            arg_len[i] = l;
            argc = i + 1;
        }
    }
    let mut env_buf = [[0u8; MAX_PATH]; 16];
    let mut env_len = [0usize; 16];
    let mut envc = 0usize;
    if envp_ptr != 0 {
        for i in 0..16 {
            let slot = envp_ptr + (i * 8) as u64;
            if !unsafe { user_range_ok(slot, 8) } { break; }
            let p = unsafe { *(slot as *const u64) };
            if p == 0 { break; }
            let l = match unsafe { user_cstr(p, &mut env_buf[i]) } {
                Some(l) => l,
                None => return err(EFAULT),
            };
            env_len[i] = l;
            envc = i + 1;
        }
    }
    let mut args: [&[u8]; 32] = [b""; 32];
    for i in 0..argc {
        args[i] = &arg_buf[i][..arg_len[i]];
    }
    let mut envs: [&[u8]; 16] = [b""; 16];
    for i in 0..envc {
        envs[i] = &env_buf[i][..env_len[i]];
    }
    let resolved = match unsafe {
        let (cc, cp, cl) = cwd_snapshot();
        fs::resolve(cc, &cp[..cl], &pbuf[..plen])
    } {
        Some(r) => r,
        None => return err(ENOENT),
    };
    let abs_len = resolved.path_len as usize;
    let image = unsafe { &mut crate::loader::PROGRAM_BUF.0 };
    let size = match fs::read(0, &resolved.path[..abs_len], 0, image) {
        Some(n) => n,
        None => return err(ENOENT),
    };
    if size < 4 || image[0..4] != *b"\x7fELF" {
        return err(ENOEXEC);
    }
    let path_str = match core::str::from_utf8(&pbuf[..plen]) {
        Ok(s) => s,
        Err(_) => return err(EINVAL),
    };
    let (cr3, entry, rsp, linux) = match crate::loader::load_exec_image(
        &image[..size], path_str, &args[..argc.max(if argc == 0 { 0 } else { argc })], &envs[..envc],
    ) {
        Some(v) => v,
        None => return err(ENOEXEC),
    };
    crate::sched::set_current_linux_abi(linux);
    crate::sched::replace_current_user(cr3, entry, rsp, 0);
}

fn linux_rename_bytes(old: &[u8], new: &[u8]) -> u64 {
    unsafe {
        let mut old_abs = [0u8; MAX_PATH];
        let mut new_abs = [0u8; MAX_PATH];
        let old_len = match absolute_path(old, &mut old_abs) {
            Some(n) => n,
            None => return err(ENOENT),
        };
        let new_len = match absolute_path(new, &mut new_abs) {
            Some(n) => n,
            None => return err(ENOENT),
        };
        if fs::rename(0, &old_abs[..old_len], &new_abs[..new_len]) { 0 } else { err(ENOENT) }
    }
}

fn linux_unlinkat(path_ptr: u64, flags: u64) -> u64 {
    let mut pbuf = [0u8; MAX_PATH];
    let plen = match unsafe { user_cstr(path_ptr, &mut pbuf) } {
        Some(l) if l > 0 => l,
        _ => return err(EFAULT),
    };
    let num = if flags & 0x200 != 0 { SYS_RMDIR } else { SYS_UNLINK };
    cubeos_dispatch(num, path_ptr, plen as u64, 0, 0, 0)
}

fn linux_getcwd(buf: u64, size: u64) -> u64 {
    if buf == 0 || size == 0 {
        return err(EINVAL);
    }
    let len = unsafe { CWD_PATH_LEN };
    if len + 1 > size as usize {
        return err(34); // ERANGE
    }
    if !unsafe { user_range_ok(buf, len + 1) } {
        return err(EFAULT);
    }
    unsafe {
        let dst = buf as *mut u8;
        for i in 0..len {
            *dst.add(i) = CWD_PATH[i];
        }
        *dst.add(len) = 0;
    }
    buf
}

fn linux_dispatch(num: u64, a1: u64, a2: u64, a3: u64, a4: u64, a5: u64) -> u64 {
    match num {
        0 => cubeos_dispatch(SYS_READ, a1, a2, a3, 0, 0),               // read
        1 => cubeos_dispatch(SYS_WRITE, a1, a2, a3, 0, 0),              // write
        2 => linux_openat(-100, a1, a2),                                // open
        3 => cubeos_dispatch(SYS_CLOSE, a1, 0, 0, 0, 0),                // close
        4 => linux_stat_path(a1, a2),                                   // stat
        5 => linux_fstat_fd(a1, a2),                                    // fstat
        6 => linux_stat_path(a1, a2),                                   // lstat
        7 => linux_poll(a1, a2, a3 as i64),                             // poll
        8 => cubeos_dispatch(SYS_LSEEK, a1, a2, a3, 0, 0),              // lseek
        9 => {                                                          // mmap
            let addr = a1;
            let len = a2;
            let prot = a3;
            let flags = a4;
            let fd = a5 as i64;
            let anon = flags & MAP_ANON != 0 || fd < 0;
            if !anon {
                return err(ENOSYS);
            }
            let mapped_flags = (flags & (MAP_FIXED | MAP_ANON)) | MAP_ANON;
            cubeos_dispatch(SYS_MMAP, addr, len, prot | PROT_WRITE, mapped_flags, 0)
        }
        10 => 0,                                                        // mprotect (страницы уже доступны)
        11 => cubeos_dispatch(SYS_MUNMAP, a1, a2, 0, 0, 0),             // munmap
        12 => cubeos_dispatch(SYS_BRK, a1, 0, 0, 0, 0),                 // brk
        13 => {                                                         // rt_sigaction
            if a3 != 0 {
                let zeros = [0u8; 32];
                if !unsafe { write_user_bytes_u64(a3, &zeros) } { return err(EFAULT); }
            }
            0
        }
        14 => {                                                         // rt_sigprocmask
            if a3 != 0 {
                if !unsafe { write_user_bytes_u64(a3, &0u64.to_le_bytes()) } { return err(EFAULT); }
            }
            0
        }
        16 => linux_ioctl(a1, a2, a3),                                  // ioctl
        17 => linux_pread64(a1, a2, a3, a4),                            // pread64
        18 => linux_pwrite64(a1, a2, a3, a4),                           // pwrite64
        19 => linux_readv(a1, a2, a3),                                  // readv
        20 => linux_writev(a1, a2, a3),                                 // writev
        21 => {                                                         // access
            let mut pbuf = [0u8; MAX_PATH];
            let plen = match unsafe { user_cstr(a1, &mut pbuf) } {
                Some(l) => l,
                None => return err(EFAULT),
            };
            match unsafe { kernel_stat_path(&pbuf[..plen]) } {
                Ok(_) => 0,
                Err(e) => e,
            }
        }
        22 => cubeos_dispatch(SYS_PIPE, a1, 0, 0, 0, 0),                // pipe
        24 => { crate::sched::tick(); 0 }                               // sched_yield
        28 => 0,                                                        // madvise
        32 => cubeos_dispatch(SYS_DUP, a1, 0, 0, 0, 0),                 // dup
        33 => cubeos_dispatch(SYS_DUP2, a1, a2, 0, 0, 0),               // dup2
        35 => cubeos_dispatch(SYS_NANOSLEEP, a1, 0, 0, 0, 0),           // nanosleep
        36 => {                                                         // getitimer
            let zeros = [0u8; 32];
            if !unsafe { write_user_bytes_u64(a2, &zeros) } { return err(EFAULT); }
            0
        }
        38 => 0,                                                        // setitimer
        39 => cubeos_dispatch(SYS_GETPID, 0, 0, 0, 0, 0),               // getpid
        56 => linux_clone(a1, a2, a3, a4, a5),                          // clone
        57 => cubeos_dispatch(SYS_FORK, 0, 0, 0, 0, 0),                 // fork
        58 => cubeos_dispatch(SYS_FORK, 0, 0, 0, 0, 0),                 // vfork
        59 => linux_execve(a1, a2, a3),                                 // execve
        60 => cubeos_dispatch(SYS_EXIT, a1, 0, 0, 0, 0),                // exit
        61 => cubeos_dispatch(SYS_WAIT4, a1, a2, a3, 0, 0),             // wait4
        62 => cubeos_dispatch(SYS_KILL, a1, a2, 0, 0, 0),               // kill
        63 => linux_write_uname(a1),                                    // uname
        72 => {                                                         // fcntl
            let cmd = a2;
            match cmd {
                0 | 1 | 2 | 3 | 4 => cubeos_dispatch(SYS_FCNTL, a1, cmd, a3, 0, 0),
                1030 => cubeos_dispatch(SYS_FCNTL, a1, 0, a3, 0, 0),    // F_DUPFD_CLOEXEC
                5 | 6 | 7 => {                                          // F_GETLK/F_SETLK/F_SETLKW
                    if cmd == 5 && a3 != 0 {
                        let zeros = [0u8; 32];
                        if !unsafe { write_user_bytes_u64(a3, &zeros) } { return err(EFAULT); }
                    }
                    0
                }
                8 | 9 | 10 | 11 => 0,                                   // F_SETOWN/F_GETOWN
                _ => err(EINVAL),
            }
        }
        73 => 0,                                                        // flock
        74 | 75 => 0,                                                   // fsync/fdatasync
        77 => {                                                         // ftruncate
            let fd = a1 as usize;
            if fd >= MAX_FD { return err(EBADF); }
            unsafe {
                let table = current_fds();
                if let FdKind::Write { slot, .. } = (*table)[fd].kind {
                    if slot < MAX_WRITE_SLOTS {
                        WRITE_SIZE[slot] = a2 as usize;
                        return 0;
                    }
                }
            }
            err(EINVAL)
        }
        78 | 217 => cubeos_dispatch(SYS_GETDENTS, a1, a2, a3, 0, 0),    // getdents/getdents64
        79 => linux_getcwd(a1, a2),                                     // getcwd
        80 => {                                                         // chdir
            let mut pbuf = [0u8; MAX_PATH];
            let plen = match unsafe { user_cstr(a1, &mut pbuf) } {
                Some(l) if l > 0 => l,
                _ => return err(EFAULT),
            };
            cubeos_dispatch(SYS_CHDIR, a1, plen as u64, 0, 0, 0)
        }
        82 => {                                                         // rename
            let mut oldb = [0u8; MAX_PATH];
            let mut newb = [0u8; MAX_PATH];
            let oldl = match unsafe { user_cstr(a1, &mut oldb) } {
                Some(l) => l,
                None => return err(EFAULT),
            };
            let newl = match unsafe { user_cstr(a2, &mut newb) } {
                Some(l) => l,
                None => return err(EFAULT),
            };
            linux_rename_bytes(&oldb[..oldl], &newb[..newl])
        }
        83 => {                                                         // mkdir
            let mut pbuf = [0u8; MAX_PATH];
            let plen = match unsafe { user_cstr(a1, &mut pbuf) } {
                Some(l) if l > 0 => l,
                _ => return err(EFAULT),
            };
            cubeos_dispatch(SYS_MKDIR, a1, plen as u64, a2, 0, 0)
        }
        84 => {                                                         // rmdir
            let mut pbuf = [0u8; MAX_PATH];
            let plen = match unsafe { user_cstr(a1, &mut pbuf) } {
                Some(l) if l > 0 => l,
                _ => return err(EFAULT),
            };
            cubeos_dispatch(SYS_RMDIR, a1, plen as u64, 0, 0, 0)
        }
        85 => linux_openat(-100, a1, O_CREAT | O_WRONLY | O_TRUNC),     // creat
        87 => {                                                         // unlink
            let mut pbuf = [0u8; MAX_PATH];
            let plen = match unsafe { user_cstr(a1, &mut pbuf) } {
                Some(l) if l > 0 => l,
                _ => return err(EFAULT),
            };
            cubeos_dispatch(SYS_UNLINK, a1, plen as u64, 0, 0, 0)
        }
        89 => err(EINVAL),                                              // readlink
        90 | 91 | 92 | 93 | 94 | 268 => 0,                              // chmod/chown/fchmodat
        95 => 0o22,                                                     // umask
        96 => linux_gettimeofday(a1, a2),                               // gettimeofday
        97 => linux_getrlimit(a1, a2),                                  // getrlimit
        98 => {                                                         // getrusage
            let zeros = [0u8; 144];
            if a2 != 0 && !unsafe { write_user_bytes_u64(a2, &zeros) } { return err(EFAULT); }
            0
        }
        102 | 104 | 107 | 108 => 0,                                     // getuid/getgid/geteuid/getegid
        109 | 105 | 106 | 112 | 113 | 114 => 0,                         // set*id/pgid/setsid
        110 => cubeos_dispatch(SYS_GETPPID, 0, 0, 0, 0, 0),             // getppid
        111 => crate::sched::current_pid(),                             // getpgrp
        121 => crate::sched::current_pid(),                             // getpgid
        131 => {                                                         // sigaltstack
            if a2 != 0 {
                let zeros = [0u8; 24];
                if !unsafe { write_user_bytes_u64(a2, &zeros) } { return err(EFAULT); }
            }
            0
        }
        135 => 0,                                                       // personality
        157 => 0,                                                       // prctl
        158 => linux_arch_prctl(a1, a2),                                // arch_prctl
        160 => 0,                                                       // setrlimit
        186 => crate::sched::current_pid(),                             // gettid
        200 | 234 => cubeos_dispatch(SYS_KILL, a1, a2, 0, 0, 0),        // tkill/tgkill
        201 => {                                                         // time
            let sec = (crate::idt::TICKS.load(core::sync::atomic::Ordering::Relaxed) / 100) as i64;
            if a1 != 0 && !unsafe { write_user_bytes_u64(a1, &sec.to_le_bytes()) } { return err(EFAULT); }
            sec as u64
        }
        202 => cubeos_dispatch(SYS_FUTEX, a1, a2, a3, 0, 0),            // futex
        203 => 0,                                                       // sched_setaffinity
        204 => {                                                         // sched_getaffinity
            if a3 != 0 {
                let mask = 1u64;
                let n = (a2 as usize).min(8);
                if n == 0 { return err(EINVAL); }
                if !unsafe { write_user_bytes_u64(a3, &mask.to_le_bytes()[..n]) } { return err(EFAULT); }
                return 8;
            }
            err(EFAULT)
        }
        218 => crate::sched::current_pid(),                             // set_tid_address
        221 => 0,                                                       // fadvise64
        228 => cubeos_dispatch(SYS_CLOCK_GETTIME, a1, a2, 0, 0, 0),     // clock_gettime
        229 => {                                                         // clock_getres
            if a2 != 0 {
                let ts = TimeSpec { tv_sec: 0, tv_nsec: 10_000_000 };
                let b = unsafe { core::slice::from_raw_parts(&ts as *const TimeSpec as *const u8, core::mem::size_of::<TimeSpec>()) };
                if !unsafe { write_user_bytes_u64(a2, b) } { return err(EFAULT); }
            }
            0
        }
        230 => cubeos_dispatch(SYS_NANOSLEEP, a3, 0, 0, 0, 0),          // clock_nanosleep
        231 => cubeos_dispatch(SYS_EXIT, a1, 0, 0, 0, 0),               // exit_group
        257 => linux_openat(a1 as i64, a2, a3),                         // openat
        258 => {                                                         // mkdirat
            let mut pbuf = [0u8; MAX_PATH];
            let plen = match unsafe { user_cstr(a2, &mut pbuf) } {
                Some(l) if l > 0 => l,
                _ => return err(EFAULT),
            };
            cubeos_dispatch(SYS_MKDIR, a2, plen as u64, a3, 0, 0)
        }
        262 => {                                                         // newfstatat
            let flags = a4;
            let mut pbuf = [0u8; MAX_PATH];
            let plen = match unsafe { user_cstr(a2, &mut pbuf) } {
                Some(l) => l,
                None => return err(EFAULT),
            };
            if plen == 0 && flags & 0x1000 != 0 {
                return linux_fstat_fd(a1, a3);
            }
            linux_stat_path(a2, a3)
        }
        263 => linux_unlinkat(a2, a3),                                  // unlinkat
        264 => {                                                         // renameat
            let mut oldb = [0u8; MAX_PATH];
            let mut newb = [0u8; MAX_PATH];
            let oldl = match unsafe { user_cstr(a2, &mut oldb) } {
                Some(l) => l,
                None => return err(EFAULT),
            };
            let newl = match unsafe { user_cstr(a4, &mut newb) } {
                Some(l) => l,
                None => return err(EFAULT),
            };
            linux_rename_bytes(&oldb[..oldl], &newb[..newl])
        }
        267 => err(EINVAL),                                             // readlinkat
        269 => {                                                         // faccessat
            let mut pbuf = [0u8; MAX_PATH];
            let plen = match unsafe { user_cstr(a2, &mut pbuf) } {
                Some(l) => l,
                None => return err(EFAULT),
            };
            match unsafe { kernel_stat_path(&pbuf[..plen]) } {
                Ok(_) => 0,
                Err(e) => e,
            }
        }
        271 => {                                                         // ppoll
            let timeout_ms = if a3 != 0 {
                let mut b = [0u8; 16];
                if !unsafe { copy_user_bytes(a3, &mut b).is_some() } { return err(EFAULT); }
                let sec = i64::from_le_bytes(b[0..8].try_into().unwrap_or([0; 8]));
                let nsec = i64::from_le_bytes(b[8..16].try_into().unwrap_or([0; 8]));
                (sec * 1000 + nsec / 1_000_000).max(0)
            } else {
                -1
            };
            linux_poll(a1, a2, timeout_ms)
        }
        273 => 0,                                                       // set_robust_list
        274 => {                                                         // get_robust_list
            if a2 != 0 {
                let zeros = [0u8; 8];
                if !unsafe { write_user_bytes_u64(a2, &zeros) } { return err(EFAULT); }
            }
            0
        }
        280 => 0,                                                       // utimensat
        291 => err(ENOSYS),                                             // epoll_create1
        293 => cubeos_dispatch(SYS_PIPE, a1, 0, 0, 0, 0),               // pipe2
        302 => linux_prlimit(a2, a3, a4),                               // prlimit64
        309 => {                                                         // getcpu
            if a1 != 0 { let _ = unsafe { write_user_bytes_u64(a1, &0u32.to_le_bytes()) }; }
            if a2 != 0 { let _ = unsafe { write_user_bytes_u64(a2, &0u32.to_le_bytes()) }; }
            0
        }
        318 => linux_getrandom(a1, a2, a3),                             // getrandom
        324 => 0,                                                       // membarrier
        332 | 334 | 435 | 436 | 437 | 439 => err(ENOSYS),               // statx/rseq/clone3/...
        _ => {
            crate::serial::send_string("[LINUX] unknown syscall=");
            print_u64(num);
            crate::serial::send_string("\n");
            err(ENOSYS)
        }
    }
}

#[no_mangle]
extern "C" fn syscall_dispatch(num: u64, a1: u64, a2: u64, a3: u64, a4: u64, a5: u64) -> u64 {
    if crate::sched::current_linux_abi() {
        linux_dispatch(num, a1, a2, a3, a4, a5)
    } else {
        cubeos_dispatch(num, a1, a2, a3, a4, a5)
    }
}
