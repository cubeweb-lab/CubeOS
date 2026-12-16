// Подсистема кодов ошибок POSIX (errno) для libc.
// Преобразует отрицательные коды возврата сисколлов ядра в глобальный errno и -1.
// Редактировал: CubeDev

use core::sync::atomic::{AtomicI32, Ordering};

pub const EPERM:  i32 = 1;
pub const ENOENT: i32 = 2;
pub const ESRCH:  i32 = 3;
pub const EINTR:  i32 = 4;
pub const EIO:    i32 = 5;
pub const ENXIO:  i32 = 6;
pub const ENOEXEC: i32 = 8;
pub const EBADF:  i32 = 9;
pub const ECHILD: i32 = 10;
pub const EAGAIN: i32 = 11;
pub const ENOMEM: i32 = 12;
pub const EACCES: i32 = 13;
pub const EFAULT: i32 = 14;
pub const EBUSY:  i32 = 16;
pub const EEXIST: i32 = 17;
pub const ENODEV: i32 = 19;
pub const ENOTDIR: i32 = 20;
pub const EISDIR: i32 = 21;
pub const EINVAL: i32 = 22;
pub const EMFILE: i32 = 24;
pub const ENOTTY: i32 = 25;
pub const ENOSPC: i32 = 28;
pub const ESPIPE: i32 = 29;
pub const EPIPE:  i32 = 32;
pub const EDOM:   i32 = 33;
pub const ERANGE: i32 = 34;
pub const ENAMETOOLONG: i32 = 36;
pub const ENOSYS: i32 = 38;
pub const ENOTEMPTY: i32 = 39;
pub const ELOOP:  i32 = 40;
pub const EOVERFLOW: i32 = 75;
pub const EILSEQ: i32 = 84;
pub const ENOTSOCK: i32 = 88;
pub const EDESTADDRREQ: i32 = 89;
pub const EMSGSIZE: i32 = 90;
pub const ENOPROTOOPT: i32 = 92;
pub const EPROTONOSUPPORT: i32 = 93;
pub const ESOCKTNOSUPPORT: i32 = 94;
pub const EOPNOTSUPP: i32 = 95;
pub const EAFNOSUPPORT: i32 = 97;
pub const EADDRINUSE: i32 = 98;
pub const EADDRNOTAVAIL: i32 = 99;
pub const ENETDOWN: i32 = 100;
pub const ENETUNREACH: i32 = 101;
pub const ENETRESET: i32 = 102;
pub const ECONNABORTED: i32 = 103;
pub const ECONNRESET: i32 = 104;
pub const ENOBUFS: i32 = 105;
pub const EISCONN: i32 = 106;
pub const ENOTCONN: i32 = 107;
pub const ETIMEDOUT: i32 = 110;
pub const ECONNREFUSED: i32 = 111;
pub const EHOSTUNREACH: i32 = 113;
pub const EINPROGRESS: i32 = 115;

static ERRNO_VAL: AtomicI32 = AtomicI32::new(0);


/// Возвращает указатель на глобальный errno (для макроса `#define errno (*__errno_location())` в C)
/// Редактировал: CubeDev
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn __errno_location() -> *mut i32 {
    ERRNO_VAL.as_ptr()
}


/// Возвращает текущее значение errno
#[inline]
pub fn get_errno() -> i32 {
    ERRNO_VAL.load(Ordering::Relaxed)
}


/// Устанавливает значение errno
#[inline]
pub fn set_errno(val: i32) {
    ERRNO_VAL.store(val, Ordering::Relaxed);
}


/// Преобразует результат сисколла: при отрицательном значении задаёт errno и возвращает -1
#[inline]
pub fn check_syscall(ret: isize) -> isize {
    if ret < 0 {
        set_errno((-ret) as i32);
        -1
    } else {
        ret
    }
}
