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
