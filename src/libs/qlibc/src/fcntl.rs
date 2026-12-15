// Функции открытия файлов, управления дескрипторами и чтения метаданных (fcntl.h, sys/stat.h).
// Редактировал: CubeDev

use crate::errno::{check_syscall, set_errno, EFAULT};
use crate::string::strlen;

pub use cube_syscall::{
    KernelStat as Stat,
    F_DUPFD, F_GETFD, F_GETFL, F_SETFD, F_SETFL,
    O_APPEND, O_CLOEXEC, O_CREAT, O_DIRECTORY, O_RDONLY, O_RDWR, O_TRUNC, O_WRONLY,
};


/// Открывает файл или директорию по пути `path`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn open(path: *const u8, flags: i32) -> i32 {
    if path.is_null() {
        set_errno(EFAULT);
        return -1;
    }

    let len = strlen(path);
    let slice = core::slice::from_raw_parts(path, len);
    check_syscall(cube_syscall::open(slice, flags as usize)) as i32
}


/// Выполняет операцию управления дескриптором `fd`
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn fcntl(fd: i32, cmd: i32, arg: usize) -> i32 {
    if fd < 0 {
        set_errno(crate::errno::EBADF);
        return -1;
    }

    if crate::net::is_socket_fd(fd) {
        const O_NONBLOCK: i32 = 0o4000;
        const O_RDWR: i32 = 0o2;
        if cmd == F_GETFL as i32 {
            return O_RDWR | if crate::net::socket_is_nonblock(fd) { O_NONBLOCK } else { 0 };
        }
        if cmd == F_SETFL as i32 {
            crate::net::socket_set_nonblock(fd, arg & O_NONBLOCK as usize != 0);
            return 0;
        }
        return 0;
    }

    check_syscall(cube_syscall::fcntl(fd as usize, cmd as usize, arg)) as i32
}


/// Получает метаданные открытого файлового дескриптора `fd`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn fstat(fd: i32, buf: *mut Stat) -> i32 {
    if fd < 0 || buf.is_null() {
        set_errno(EFAULT);
        return -1;
    }

    check_syscall(cube_syscall::fstat(fd as usize, &mut *buf)) as i32
}


/// Получает метаданные файла или директории по пути `path`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn stat(path: *const u8, buf: *mut Stat) -> i32 {
    if path.is_null() || buf.is_null() {
        set_errno(EFAULT);
        return -1;
    }

    let len = strlen(path);
    let slice = core::slice::from_raw_parts(path, len);
    check_syscall(cube_syscall::stat(slice, &mut *buf)) as i32
}


/// Создаёт новую директорию по пути `path`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn mkdir(path: *const u8, mode: u32) -> i32 {
    if path.is_null() {
        set_errno(EFAULT);
        return -1;
    }

    let len = strlen(path);
    let slice = core::slice::from_raw_parts(path, len);
    check_syscall(cube_syscall::mkdir(slice, mode as usize)) as i32
}


/// Создаёт файл (эквивалент open с O_CREAT|O_TRUNC|O_WRONLY)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn creat(path: *const u8, mode: u32) -> i32 {
    let _ = mode;
    crate::fcntl::open(path, (O_CREAT | O_TRUNC | O_WRONLY) as i32)
}

/// Открывает файл относительно директории
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn openat(dirfd: i32, path: *const u8, flags: i32) -> i32 {
    // AT_FDCWD или любой дескриптор: относительные пути разрешает ядро.
    if dirfd == -100 || dirfd >= 0 {
        crate::fcntl::open(path, flags)
    } else {
        set_errno(crate::errno::EBADF);
        -1
    }
}

/// Сообщает ядру о планируемом доступе к файлу
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn posix_fadvise(_fd: i32, _offset: i64, _len: i64, _advice: i32) -> i32 {
    0
}

/// Резервирует место в файле (не поддерживается)
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn posix_fallocate(_fd: i32, _offset: i64, _len: i64) -> i32 {
    crate::errno::ENOSYS
}
