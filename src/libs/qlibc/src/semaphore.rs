// Именованные и безымянные семафоры (semaphore.h) поверх атомарных операций и futex.
// Редактировал: CubeDev

use core::sync::atomic::{AtomicU32, Ordering};
use crate::errno::{set_errno, EAGAIN, EEXIST, EFAULT, EINVAL, ENAMETOOLONG, ENOENT, ETIMEDOUT};

#[repr(C)]
pub struct Sem {
    pub value: AtomicU32,
}

// Именованные семафоры POSIX (sem_open/sem_close/sem_unlink), хранятся in-process.
const MAX_NAMED_SEMS: usize = 32;
const SEM_NAME_MAX: usize = 64;

struct NamedSem {
    used: bool,
    unlinked: bool,
    name_len: usize,
    refs: u32,
    name: [u8; SEM_NAME_MAX],
    sem: Sem,
}

impl NamedSem {
    const fn new() -> Self {
        Self {
            used: false,
            unlinked: false,
            name_len: 0,
            refs: 0,
            name: [0; SEM_NAME_MAX],
            sem: Sem { value: AtomicU32::new(0) },
        }
    }
}

static mut NAMED_SEMS: [NamedSem; MAX_NAMED_SEMS] = [const { NamedSem::new() }; MAX_NAMED_SEMS];

unsafe fn validate_sem_name(name: *const u8) -> Result<(usize, [u8; SEM_NAME_MAX]), i32> {
    if name.is_null() {
        return Err(EFAULT);
    }
    let mut len = 0usize;
    while len < SEM_NAME_MAX && *name.add(len) != 0 {
        len += 1;
    }
    if len == SEM_NAME_MAX {
        return Err(ENAMETOOLONG);
    }
    if len == 0 || *name != b'/' {
        return Err(EINVAL);
    }
    for i in 1..len {
        if *name.add(i) == b'/' {
            return Err(EINVAL);
        }
    }
    let mut bytes = [0u8; SEM_NAME_MAX];
    bytes[..len].copy_from_slice(core::slice::from_raw_parts(name, len));
    Ok((len, bytes))
}

unsafe fn find_named(name: &[u8]) -> Option<usize> {
    for i in 0..MAX_NAMED_SEMS {
        let e = &NAMED_SEMS[i];
        if e.used && !e.unlinked && e.name_len == name.len() && &e.name[..e.name_len] == name {
            return Some(i);
        }
    }
    None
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

/// Открывает или создаёт именованный семафор
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sem_open(name: *const u8, oflag: i32) -> *mut Sem {
    const O_CREAT: i32 = 0o100;
    const O_EXCL: i32 = 0o200;

    let (len, bytes) = match validate_sem_name(name) {
        Ok(v) => v,
        Err(e) => {
            set_errno(e);
            return core::ptr::null_mut();
        }
    };
    let create = (oflag & O_CREAT) != 0;
    let excl = (oflag & O_EXCL) != 0;

    if let Some(idx) = find_named(&bytes[..len]) {
        if create && excl {
            set_errno(EEXIST);
            return core::ptr::null_mut();
        }
        NAMED_SEMS[idx].refs = NAMED_SEMS[idx].refs.saturating_add(1);
        return &mut NAMED_SEMS[idx].sem as *mut Sem;
    }

    if !create {
        set_errno(ENOENT);
        return core::ptr::null_mut();
    }

    for i in 0..MAX_NAMED_SEMS {
        if !NAMED_SEMS[i].used || (NAMED_SEMS[i].unlinked && NAMED_SEMS[i].refs == 0) {
            let e = &mut NAMED_SEMS[i];
            e.used = true;
            e.unlinked = false;
            e.name_len = len;
            e.refs = 1;
            e.name = bytes;
            e.sem.value.store(1, Ordering::Release);
            return &mut e.sem as *mut Sem;
        }
    }
    set_errno(crate::errno::ENOMEM);
    core::ptr::null_mut()
}

/// Закрывает дескриптор именованного семафора
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sem_close(sem: *mut Sem) -> i32 {
    if sem.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    for i in 0..MAX_NAMED_SEMS {
        let addr = &NAMED_SEMS[i].sem as *const Sem as usize;
        if NAMED_SEMS[i].used && addr == sem as usize {
            if NAMED_SEMS[i].refs > 0 {
                NAMED_SEMS[i].refs -= 1;
            }
            if NAMED_SEMS[i].unlinked && NAMED_SEMS[i].refs == 0 {
                NAMED_SEMS[i].used = false;
            }
            return 0;
        }
    }
    set_errno(EINVAL);
    -1
}

/// Удаляет имя именованного семафора
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sem_unlink(name: *const u8) -> i32 {
    let (len, bytes) = match validate_sem_name(name) {
        Ok(v) => v,
        Err(e) => {
            set_errno(e);
            return -1;
        }
    };
    if let Some(idx) = find_named(&bytes[..len]) {
        NAMED_SEMS[idx].unlinked = true;
        if NAMED_SEMS[idx].refs == 0 {
            NAMED_SEMS[idx].used = false;
        }
        return 0;
    }
    set_errno(ENOENT);
    -1
}
