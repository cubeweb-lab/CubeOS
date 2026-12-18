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
    let mut resolved = [0u8; crate::unistd::PATH_BUF_MAX];
    let rlen = match crate::unistd::resolve_symlinks(slice, &mut resolved) {
        Ok(n) => n,
        Err(e) => {
            set_errno(e);
            return -1;
        }
    };
    let ret = check_syscall(cube_syscall::open(&resolved[..rlen], flags as usize)) as i32;
    if ret >= 0 {
        crate::unistd::fd_record_path(ret, &resolved[..rlen]);
    }
    ret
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
    let mut resolved = [0u8; crate::unistd::PATH_BUF_MAX];
    let rlen = match crate::unistd::resolve_symlinks(slice, &mut resolved) {
        Ok(n) => n,
        Err(e) => {
            set_errno(e);
            return -1;
        }
    };
    check_syscall(cube_syscall::stat(&resolved[..rlen], &mut *buf)) as i32
}


/// Получает метаданные файла без перехода по символической ссылке
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn lstat(path: *const u8, buf: *mut Stat) -> i32 {
    if path.is_null() || buf.is_null() {
        set_errno(EFAULT);
        return -1;
    }

    let len = strlen(path);
    let slice = core::slice::from_raw_parts(path, len);
    if let Some(target_len) = crate::unistd::symlink_target_len(slice) {
        let st = &mut *buf;
        *st = Stat::default();
        st.st_mode = 0o120777; // S_IFLNK | 0777
        st.st_nlink = 1;
        st.st_size = target_len as u64;
        st.st_blksize = 4096;
        return 0;
    }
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

/// Гарантирует место в файле, увеличивая его до offset+len
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn posix_fallocate(fd: i32, offset: i64, len: i64) -> i32 {
    if fd < 0 {
        return crate::errno::EBADF;
    }
    if offset < 0 || len < 0 {
        return crate::errno::EINVAL;
    }
    let end = match offset.checked_add(len) {
        Some(v) => v,
        None => return crate::errno::EOVERFLOW,
    };
    if len == 0 {
        return 0;
    }

    let mut st = Stat::default();
    if check_syscall(cube_syscall::fstat(fd as usize, &mut st)) < 0 {
        return crate::errno::get_errno();
    }
    if end <= st.st_size as i64 {
        return 0;
    }
    if crate::unistd::ftruncate(fd, end) != 0 {
        return crate::errno::get_errno();
    }
    0
}
