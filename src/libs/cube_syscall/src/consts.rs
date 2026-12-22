pub const SYS_READ:          usize = 0;
pub const SYS_WRITE:         usize = 1;
pub const SYS_OPEN:          usize = 2;
pub const SYS_CLOSE:         usize = 3;
pub const SYS_EXIT:          usize = 5;
pub const SYS_LSEEK:         usize = 8;
pub const SYS_MMAP:          usize = 9;
pub const SYS_MUNMAP:        usize = 10;
pub const SYS_GETDENTS:      usize = 11;
pub const SYS_GETCWD:        usize = 12;
pub const SYS_CHDIR:         usize = 13;
pub const SYS_MKDIR:         usize = 14;
pub const SYS_BRK:           usize = 15;
pub const SYS_FCNTL:         usize = 16;
pub const SYS_STAT:          usize = 17;
pub const SYS_SIGACTION:     usize = 18;
pub const SYS_SIGPROCMASK:   usize = 19;
pub const SYS_PIPE:          usize = 22;
pub const SYS_DUP:           usize = 32;
pub const SYS_DUP2:          usize = 33;
pub const SYS_UNLINK:        usize = 34;
pub const SYS_NANOSLEEP:     usize = 35;
pub const SYS_GETPID:        usize = 39;
pub const SYS_FSTAT:         usize = 50;
pub const SYS_CLONE:         usize = 56;
pub const SYS_FORK:          usize = 57;
pub const SYS_EXECVE:        usize = 59;
pub const SYS_WAIT4:         usize = 61;
pub const SYS_KILL:          usize = 62;
pub const SYS_DEBUG:         usize = 78;
pub const SYS_RENAME:        usize = 82;
pub const SYS_EXEC:          usize = 99;
pub const SYS_FB_INFO:       usize = 100;
pub const SYS_FB_MAP:        usize = 101;
pub const SYS_LOAD_DRIVER:   usize = 102;
pub const SYS_DRIVER_COUNT:  usize = 103;
pub const SYS_DRIVER_INFO:   usize = 104;
pub const SYS_RMDIR:         usize = 105;
pub const SYS_GETPPID:       usize = 110;
pub const SYS_FUTEX:         usize = 202;
pub const SYS_CLOCK_GETTIME: usize = 228;

// Константы защиты и флагов mmap
// Редактировал: CubeDev
pub const PROT_NONE:  usize = 0x0;
pub const PROT_READ:  usize = 0x1;
pub const PROT_WRITE: usize = 0x2;
pub const PROT_EXEC:  usize = 0x4;

pub const MAP_SHARED:    usize = 0x01;
pub const MAP_PRIVATE:   usize = 0x02;
pub const MAP_FIXED:     usize = 0x10;
pub const MAP_ANONYMOUS: usize = 0x20;

// Команды fcntl
// Редактировал: CubeDev
pub const F_DUPFD: usize = 0;
pub const F_GETFD: usize = 1;
pub const F_SETFD: usize = 2;
pub const F_GETFL: usize = 3;
pub const F_SETFL: usize = 4;

// Идентификаторы часов для clock_gettime
// Редактировал: CubeDev
pub const CLOCK_REALTIME:  usize = 0;
pub const CLOCK_MONOTONIC: usize = 1;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DriverInfo {
    pub name: [u8; 32],
    pub pid: u64,
    pub abi: u32,
    pub flags: u32,
}

impl DriverInfo {
    pub fn name(&self) -> &str {
        let len = self.name.iter().position(|&b| b == 0).unwrap_or(self.name.len());
        core::str::from_utf8(&self.name[..len]).unwrap_or("")
    }
}
pub const O_RDONLY:    usize = 0o0;
pub const O_WRONLY:    usize = 0o1;
pub const O_RDWR:      usize = 0o2;
pub const O_CREAT:     usize = 0o100;
pub const O_TRUNC:     usize = 0o1000;
pub const O_APPEND:    usize = 0o2000;
pub const O_DIRECTORY: usize = 0o200000;
pub const O_CLOEXEC:   usize = 0o2000000;

pub const SEEK_SET: usize = 0;
pub const SEEK_CUR: usize = 1;
pub const SEEK_END: usize = 2;

pub const DT_UNKNOWN: u8 = 0;
pub const DT_REG:     u8 = 8;
pub const DT_DIR:     u8 = 4;

pub const STDIN:  usize = 0;
pub const STDOUT: usize = 1;
pub const STDERR: usize = 2;
