// POSIX-сигналы (signal.h): kill, sigaction, sigprocmask и стандартные номера сигналов.
// Редактировал: CubeDev

use crate::errno::{check_syscall, set_errno, EFAULT};

pub const SIGHUP:  i32 = 1;
pub const SIGINT:  i32 = 2;
pub const SIGQUIT: i32 = 3;
pub const SIGILL:  i32 = 4;
pub const SIGABRT: i32 = 6;
pub const SIGKILL: i32 = 9;
pub const SIGSEGV: i32 = 11;
pub const SIGPIPE: i32 = 13;
pub const SIGTERM: i32 = 15;
pub const SIGCHLD: i32 = 17;
pub const SIGSTOP: i32 = 19;

pub const SIG_BLOCK:   i32 = 0;
pub const SIG_UNBLOCK: i32 = 1;
pub const SIG_SETMASK: i32 = 2;


/// Отправляет сигнал `sig` процессу `pid`
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn kill(pid: i32, sig: i32) -> i32 {
    if pid <= 0 || sig < 0 {
        set_errno(crate::errno::EINVAL);
        return -1;
    }

    check_syscall(cube_syscall::kill(pid as usize, sig as u32)) as i32
}


/// Устанавливает обработчик сигнала `sig` и возвращает предыдущий
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn signal(sig: i32, handler: usize) -> isize {
    if sig <= 0 {
        set_errno(crate::errno::EINVAL);
        return -1;
    }

    check_syscall(cube_syscall::sigaction(sig as u32, handler))
}


/// Изменяет или считывает маску заблокированных сигналов процесса
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sigprocmask(how: i32, set: *const u64, oldset: *mut u64) -> i32 {
    if how < 0 {
        set_errno(crate::errno::EINVAL);
        return -1;
    }

    let set_opt = if set.is_null() { None } else { Some(&*set) };
    let old_opt = if oldset.is_null() { None } else { Some(&mut *oldset) };
    if set_opt.is_none() && old_opt.is_none() {
        set_errno(EFAULT);
        return -1;
    }

    check_syscall(cube_syscall::sigprocmask(how as usize, set_opt, old_opt)) as i32
}
