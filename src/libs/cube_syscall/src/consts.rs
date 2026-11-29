pub const SYS_READ:     usize = 0;
pub const SYS_WRITE:    usize = 1;
pub const SYS_OPEN:     usize = 2;
pub const SYS_CLOSE:    usize = 3;
pub const SYS_EXIT:     usize = 5;
pub const SYS_GETDENTS: usize = 11;
pub const SYS_GETCWD:   usize = 12;
pub const SYS_CHDIR:    usize = 13;
pub const SYS_MKDIR:    usize = 14;
pub const SYS_UNLINK:   usize = 34;
pub const SYS_RENAME:   usize = 82;
pub const SYS_FSTAT:    usize = 50;
// TODO: implement SYS_FSTAT in the kernel or remove this unused constant.
pub const SYS_DEBUG:    usize = 78;
pub const SYS_EXEC:     usize = 99;
pub const SYS_FB_INFO:  usize = 100;
pub const SYS_FB_MAP:   usize = 101;
pub const SYS_LOAD_DRIVER: usize = 102;
pub const SYS_DRIVER_COUNT: usize = 103;
pub const SYS_DRIVER_INFO: usize = 104;
pub const SYS_UPTIME_MS: usize = 109;
pub const SYS_NET_REQUEST: usize = 110;
pub const SYS_NET_TAKE_REQUEST: usize = 111;
pub const SYS_NET_RESULT: usize = 112;
pub const SYS_NET_TAKE_RESULT: usize = 113;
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
