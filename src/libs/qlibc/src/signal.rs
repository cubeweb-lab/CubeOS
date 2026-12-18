// POSIX-сигналы (signal.h): kill, sigaction, sigprocmask и стандартные номера сигналов.
// Редактировал: CubeDev

use crate::errno::{check_syscall, set_errno, EFAULT};
use core::sync::atomic::{AtomicU64, Ordering};

// Ожидающие сигналы, отправленные текущему процессу через libc kill/raise.
// Ядро хранит собственную маску, но не отдаёт её пользователю.
static PENDING: AtomicU64 = AtomicU64::new(0);

fn waitable_mask() -> u64 {
    !((1u64 << SIGKILL) | (1u64 << SIGSTOP))
}

unsafe fn take_pending(set: u64) -> Option<i32> {
    loop {
        let current = PENDING.load(Ordering::SeqCst);
        let ready = current & set & waitable_mask();
        if ready == 0 {
            return None;
        }
        let sig = ready.trailing_zeros() as i32;
        if PENDING.compare_exchange(current, current & !(1u64 << sig), Ordering::SeqCst, Ordering::SeqCst).is_ok() {
            return Some(sig);
        }
    }
}

pub const SIGHUP:  i32 = 1;
pub const SIGINT:  i32 = 2;
pub const SIGQUIT: i32 = 3;
pub const SIGILL:  i32 = 4;
pub const SIGTRAP: i32 = 5;
pub const SIGABRT: i32 = 6;
pub const SIGBUS:  i32 = 7;
pub const SIGFPE:  i32 = 8;
pub const SIGKILL: i32 = 9;
pub const SIGUSR1: i32 = 10;
pub const SIGSEGV: i32 = 11;
pub const SIGUSR2: i32 = 12;
pub const SIGPIPE: i32 = 13;
pub const SIGALRM: i32 = 14;
pub const SIGTERM: i32 = 15;
pub const SIGCHLD: i32 = 17;
pub const SIGCONT: i32 = 18;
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

    if sig > 31 {
        set_errno(crate::errno::EINVAL);
        return -1;
    }

    let ret = check_syscall(cube_syscall::kill(pid as usize, sig as u32)) as i32;
    if ret == 0 && sig > 0 && pid == cube_syscall::getpid() as i32 {
        PENDING.fetch_or(1u64 << sig, Ordering::SeqCst);
    }
    ret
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


/// Отправляет сигнал группе процессов
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn killpg(pgrp: i32, sig: i32) -> i32 {
    if pgrp <= 0 {
        set_errno(crate::errno::EINVAL);
        return -1;
    }
    kill(pgrp, sig)
}

/// Возвращает набор ожидающих сигналов
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sigpending(set: *mut u64) -> i32 {
    if set.is_null() {
        set_errno(EFAULT);
        return -1;
    }
    *set = PENDING.load(Ordering::SeqCst);
    0
}

unsafe fn validate_wait_set(set: *const u64) -> Result<u64, i32> {
    if set.is_null() {
        return Err(EFAULT);
    }
    let value = *set;
    if value & waitable_mask() == 0 {
        return Err(crate::errno::EINVAL);
    }
    Ok(value)
}

unsafe fn sleep_briefly() {
    let req = crate::time::TimeSpec { tv_sec: 0, tv_nsec: 1_000_000 };
    let _ = cube_syscall::nanosleep(&req, None);
}

/// Ожидает сигнал из набора
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sigwait(set: *const u64, sig: *mut i32) -> i32 {
    if sig.is_null() {
        set_errno(EFAULT);
        return -1;
    }
    let mask = match validate_wait_set(set) {
        Ok(v) => v,
        Err(e) => {
            set_errno(e);
            return -1;
        }
    };
    loop {
        if let Some(s) = take_pending(mask) {
            *sig = s;
            return 0;
        }
        sleep_briefly();
    }
}

/// Ожидает сигнал с дополнительной информацией
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sigwaitinfo(set: *const u64, info: *mut u8) -> i32 {
    let mask = match validate_wait_set(set) {
        Ok(v) => v,
        Err(e) => {
            set_errno(e);
            return -1;
        }
    };
    loop {
        if let Some(s) = take_pending(mask) {
            if !info.is_null() {
                *(info as *mut i32) = s;
            }
            return s;
        }
        sleep_briefly();
    }
}

/// Ожидает сигнал с таймаутом
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sigtimedwait(
    set: *const u64,
    info: *mut u8,
    timeout: *const crate::time::TimeSpec,
) -> i32 {
    let mask = match validate_wait_set(set) {
        Ok(v) => v,
        Err(e) => {
            set_errno(e);
            return -1;
        }
    };
    if timeout.is_null() {
        return sigwaitinfo(set, info);
    }
    let ts = &*timeout;
    if ts.tv_sec < 0 || ts.tv_nsec < 0 || ts.tv_nsec >= 1_000_000_000 {
        set_errno(crate::errno::EINVAL);
        return -1;
    }

    let mut now = crate::time::TimeSpec::default();
    if crate::time::clock_gettime(crate::time::CLOCK_MONOTONIC as i32, &mut now) != 0 {
        return -1;
    }
    let deadline_sec = now.tv_sec.saturating_add(ts.tv_sec);
    let mut deadline_nsec = now.tv_nsec + ts.tv_nsec;
    let mut deadline_sec = deadline_sec;
    if deadline_nsec >= 1_000_000_000 {
        deadline_nsec -= 1_000_000_000;
        deadline_sec = deadline_sec.saturating_add(1);
    }

    loop {
        if let Some(s) = take_pending(mask) {
            if !info.is_null() {
                *(info as *mut i32) = s;
            }
            return s;
        }
        if crate::time::clock_gettime(crate::time::CLOCK_MONOTONIC as i32, &mut now) != 0 {
            return -1;
        }
        if now.tv_sec > deadline_sec
            || (now.tv_sec == deadline_sec && now.tv_nsec >= deadline_nsec)
        {
            set_errno(crate::errno::EAGAIN);
            return -1;
        }
        sleep_briefly();
    }
}

/// Печатает сообщение о сигнале в stderr
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn psignal(sig: i32, s: *const u8) {
    if !s.is_null() {
        let len = crate::string::strlen(s);
        let _ = crate::unistd::write(2, s, len);
        let colon: [u8; 2] = [b':', b' '];
        let _ = crate::unistd::write(2, colon.as_ptr(), 2);
    }
    let msg = crate::string::strsignal(sig);
    let len = crate::string::strlen(msg);
    let _ = crate::unistd::write(2, msg, len);
    let nl: [u8; 1] = [b'\n'];
    let _ = crate::unistd::write(2, nl.as_ptr(), 1);
}
