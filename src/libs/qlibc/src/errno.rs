// Подсистема кодов ошибок POSIX (errno) для libc.
// Преобразует отрицательные коды возврата сисколлов ядра в глобальный errno и -1.
// Редактировал: CubeDev

use core::sync::atomic::{AtomicI32, Ordering};

pub const EPERM:  i32 = 1;
pub const ENOENT: i32 = 2;
pub const EINTR:  i32 = 4;
pub const EIO:    i32 = 5;
pub const EBADF:  i32 = 9;
pub const ENOMEM: i32 = 12;
pub const EACCES: i32 = 13;
pub const EFAULT: i32 = 14;
pub const EEXIST: i32 = 17;
pub const ENOTDIR: i32 = 20;
pub const EISDIR: i32 = 21;
pub const EINVAL: i32 = 22;
pub const EMFILE: i32 = 24;
pub const ESPIPE: i32 = 29;
pub const ERANGE: i32 = 34;
pub const ENOSYS: i32 = 38;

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
