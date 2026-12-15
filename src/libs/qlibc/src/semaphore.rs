// Именованные и безымянные семафоры (semaphore.h) поверх атомарных операций и futex.
// Редактировал: CubeDev

use core::sync::atomic::{AtomicU32, Ordering};
use crate::errno::{set_errno, EAGAIN, EINVAL, ENOSYS, ETIMEDOUT};

#[repr(C)]
pub struct Sem {
    pub value: AtomicU32,
}

/// Инициализирует семафор
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sem_init(sem: *mut Sem, _pshared: i32, value: u32) -> i32 {
    if sem.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    (*sem).value.store(value, Ordering::Release);
    0
}

/// Уничтожает семафор
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sem_destroy(sem: *mut Sem) -> i32 {
    if sem.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    (*sem).value.store(0, Ordering::Release);
    0
}

/// Уменьшает значение семафора, блокируясь при нуле
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sem_wait(sem: *mut Sem) -> i32 {
    if sem.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    loop {
        let current = (*sem).value.load(Ordering::Acquire);
        if current > 0
            && (*sem)
                .value
                .compare_exchange(current, current - 1, Ordering::Acquire, Ordering::Relaxed)
                .is_ok()
        {
            return 0;
        }
        let _ = cube_syscall::futex(
            &(*sem).value as *const AtomicU32 as *const u32,
            0,
            0,
        );
    }
}

/// Пытается уменьшить семафор без блокировки
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sem_trywait(sem: *mut Sem) -> i32 {
    if sem.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    let current = (*sem).value.load(Ordering::Acquire);
    if current > 0
        && (*sem)
            .value
            .compare_exchange(current, current - 1, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
    {
        0
    } else {
        set_errno(EAGAIN);
        -1
    }
}

/// Уменьшает семафор с ограничением по времени (абсолютное время)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sem_timedwait(sem: *mut Sem, abs_timeout: *const crate::time::TimeSpec) -> i32 {
    if sem.is_null() || abs_timeout.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    loop {
        if sem_trywait(sem) == 0 {
            return 0;
        }
        let mut now = crate::time::TimeSpec::default();
        if crate::time::clock_gettime(crate::time::CLOCK_REALTIME as i32, &mut now) != 0 {
            return -1;
        }
        if now.tv_sec > (*abs_timeout).tv_sec
            || (now.tv_sec == (*abs_timeout).tv_sec && now.tv_nsec >= (*abs_timeout).tv_nsec)
        {
            set_errno(ETIMEDOUT);
            return -1;
        }
        let mut delay = crate::time::TimeSpec {
            tv_sec: 0,
            tv_nsec: 1_000_000,
        };
        let _ = crate::time::nanosleep(&delay, core::ptr::null_mut());
        let _ = &mut delay;
    }
}

/// Увеличивает значение семафора и будит ожидающих
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sem_post(sem: *mut Sem) -> i32 {
    if sem.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    (*sem).value.fetch_add(1, Ordering::Release);
    let _ = cube_syscall::futex(
        &(*sem).value as *const AtomicU32 as *const u32,
        1,
        1,
    );
    0
}

/// Возвращает текущее значение семафора
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sem_getvalue(sem: *mut Sem, sval: *mut i32) -> i32 {
    if sem.is_null() || sval.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    *sval = (*sem).value.load(Ordering::Acquire) as i32;
    0
}

// Именованные семафоры требуют файловой системы общего доступа; пока не поддерживаются.
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn sem_open(_name: *const u8, _oflag: i32) -> *mut Sem {
    set_errno(ENOSYS);
    core::ptr::null_mut()
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn sem_close(_sem: *mut Sem) -> i32 {
    set_errno(ENOSYS);
    -1
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn sem_unlink(_name: *const u8) -> i32 {
    set_errno(ENOSYS);
    -1
}
