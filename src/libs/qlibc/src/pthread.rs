// Потоки и синхронизация POSIX (pthread.h) поверх clone/futex.
// Редактировал: CubeDev

use core::sync::atomic::{AtomicU32, Ordering};
use crate::errno::{set_errno, EAGAIN, EINVAL, ENOMEM, ETIMEDOUT};
use crate::stdlib::malloc;

pub type PthreadT = usize;

const THREAD_STACK_SIZE: usize = 65536;
const MAX_KEYS: usize = 32;

#[repr(C)]
pub struct PthreadMutex {
    pub state: AtomicU32,
    pub kind: i32,
}

impl PthreadMutex {
    pub const fn new() -> Self {
        Self { state: AtomicU32::new(0), kind: 0 }
    }
}

#[repr(C)]
pub struct PthreadCond {
    pub seq: AtomicU32,
}

#[repr(C)]
pub struct PthreadRwlock {
    pub state: AtomicU32,
}

#[repr(C)]
pub struct PthreadOnce {
    pub state: AtomicU32,
}

#[repr(C)]
pub struct PthreadAttr {
    pub detachstate: i32,
    pub stacksize: usize,
}

#[repr(C)]
pub struct PthreadMutexAttr {
    pub kind: i32,
}

#[repr(C)]
pub struct PthreadCondAttr {
    pub pshared: i32,
}

#[repr(C)]
pub struct PthreadRwlockAttr {
    pub pshared: i32,
}

static mut KEY_VALUES: [usize; MAX_KEYS] = [0; MAX_KEYS];
static mut KEY_DTORS: [Option<extern "C" fn(*mut u8)>; MAX_KEYS] = [None; MAX_KEYS];
static mut KEY_USED: [bool; MAX_KEYS] = [false; MAX_KEYS];

extern "C" {
    // Точка входа нового потока, определена в sysroot/setjmp.S.
    fn __cube_pthread_trampoline();
}

/// Создаёт новый поток выполнения
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_create(
    thread: *mut PthreadT,
    attr: *const PthreadAttr,
    start_routine: Option<extern "C" fn(*mut u8) -> *mut u8>,
    arg: *mut u8,
) -> i32 {
    if thread.is_null() || start_routine.is_none() {
        return EINVAL;
    }

    let stack_size = if attr.is_null() || (*attr).stacksize == 0 {
        THREAD_STACK_SIZE
    } else {
        (*attr).stacksize
    };
    let stack = malloc(stack_size);
    if stack.is_null() {
        set_errno(ENOMEM);
        return ENOMEM;
    }

    // Кладём на вершину стека пару (start_routine, arg) для ассемблерной точки входа.
    let mut sp = (stack as usize + stack_size) & !15;
    sp -= 16;
    let slot = sp as *mut usize;
    *slot = start_routine.unwrap() as usize;
    *slot.add(1) = arg as usize;

    let tid = cube_syscall::clone(__cube_pthread_trampoline as usize, sp);
    if tid < 0 {
        crate::stdlib::free(stack);
        return (-tid) as i32;
    }

    *thread = tid as PthreadT;
    0
}

/// Ожидает завершения потока (в CubeOS потоки завершаются вместе с процессом)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_join(_thread: PthreadT, retval: *mut *mut u8) -> i32 {
    if !retval.is_null() {
        *retval = core::ptr::null_mut();
    }
    crate::sched::sched_yield();
    0
}

/// Отсоединяет поток
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn pthread_detach(_thread: PthreadT) -> i32 {
    0
}

/// Завершает текущий поток
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn pthread_exit(_retval: *mut u8) -> ! {
    cube_syscall::exit(0)
}

/// Возвращает идентификатор текущего потока
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn pthread_self() -> PthreadT {
    cube_syscall::getpid() as PthreadT
}

/// Сравнивает идентификаторы потоков
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn pthread_equal(t1: PthreadT, t2: PthreadT) -> i32 {
    (t1 == t2) as i32
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_attr_init(attr: *mut PthreadAttr) -> i32 {
    if attr.is_null() {
        return EINVAL;
    }
    (*attr).detachstate = 0;
    (*attr).stacksize = THREAD_STACK_SIZE;
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_attr_destroy(_attr: *mut PthreadAttr) -> i32 {
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_attr_setdetachstate(attr: *mut PthreadAttr, state: i32) -> i32 {
    if attr.is_null() {
        return EINVAL;
    }
    (*attr).detachstate = state;
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_attr_getdetachstate(attr: *const PthreadAttr, state: *mut i32) -> i32 {
    if attr.is_null() || state.is_null() {
        return EINVAL;
    }
    *state = (*attr).detachstate;
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_attr_setstacksize(attr: *mut PthreadAttr, size: usize) -> i32 {
    if attr.is_null() || size < 4096 {
        return EINVAL;
    }
    (*attr).stacksize = size;
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_attr_getstacksize(attr: *const PthreadAttr, size: *mut usize) -> i32 {
    if attr.is_null() || size.is_null() {
        return EINVAL;
    }
    *size = (*attr).stacksize;
    0
}

#[inline]
fn futex_wait(addr: *const AtomicU32, expected: u32) {
    let _ = cube_syscall::futex(addr as *const u32, 0, expected);
}

#[inline]
fn futex_wake(addr: *const AtomicU32) {
    let _ = cube_syscall::futex(addr as *const u32, 1, 1);
}

/// Инициализирует мьютекс
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_mutex_init(mutex: *mut PthreadMutex, attr: *const PthreadMutexAttr) -> i32 {
    if mutex.is_null() {
        return EINVAL;
    }
    (*mutex).state.store(0, Ordering::Release);
    (*mutex).kind = if attr.is_null() { 0 } else { (*attr).kind };
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_mutex_destroy(mutex: *mut PthreadMutex) -> i32 {
    if mutex.is_null() {
        return EINVAL;
    }
    if (*mutex).state.load(Ordering::Acquire) != 0 {
        return 16; // EBUSY
    }
    0
}

/// Захватывает мьютекс, при занятости ожидает через futex
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_mutex_lock(mutex: *mut PthreadMutex) -> i32 {
    if mutex.is_null() {
        return EINVAL;
    }

    loop {
        if (*mutex)
            .state
            .compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
        {
            return 0;
        }
        futex_wait(&(*mutex).state, 1);
    }
}

/// Пытается захватить мьютекс без блокировки
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_mutex_trylock(mutex: *mut PthreadMutex) -> i32 {
    if mutex.is_null() {
        return EINVAL;
    }
    if (*mutex)
        .state
        .compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed)
        .is_ok()
    {
        0
    } else {
        EAGAIN
    }
}

/// Освобождает мьютекс и пробуждает ожидающий поток
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_mutex_unlock(mutex: *mut PthreadMutex) -> i32 {
    if mutex.is_null() {
        return EINVAL;
    }
    (*mutex).state.store(0, Ordering::Release);
    futex_wake(&(*mutex).state);
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_mutexattr_init(attr: *mut PthreadMutexAttr) -> i32 {
    if attr.is_null() {
        return EINVAL;
    }
    (*attr).kind = 0;
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_mutexattr_destroy(_attr: *mut PthreadMutexAttr) -> i32 {
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_mutexattr_settype(attr: *mut PthreadMutexAttr, kind: i32) -> i32 {
    if attr.is_null() {
        return EINVAL;
    }
    (*attr).kind = kind;
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_mutexattr_gettype(attr: *const PthreadMutexAttr, kind: *mut i32) -> i32 {
    if attr.is_null() || kind.is_null() {
        return EINVAL;
    }
    *kind = (*attr).kind;
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_cond_init(cond: *mut PthreadCond, _attr: *const PthreadCondAttr) -> i32 {
    if cond.is_null() {
        return EINVAL;
    }
    (*cond).seq.store(0, Ordering::Release);
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_cond_destroy(_cond: *mut PthreadCond) -> i32 {
    0
}

/// Ожидает сигнала на условной переменной
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_cond_wait(cond: *mut PthreadCond, mutex: *mut PthreadMutex) -> i32 {
    if cond.is_null() || mutex.is_null() {
        return EINVAL;
    }
    let observed = (*cond).seq.load(Ordering::Acquire);
    pthread_mutex_unlock(mutex);
    while (*cond).seq.load(Ordering::Acquire) == observed {
        futex_wait(&(*cond).seq, observed);
    }
    pthread_mutex_lock(mutex);
    0
}

/// Ожидает сигнала с таймаутом по абсолютному времени
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_cond_timedwait(
    cond: *mut PthreadCond,
    mutex: *mut PthreadMutex,
    abstime: *const crate::time::TimeSpec,
) -> i32 {
    if cond.is_null() || mutex.is_null() || abstime.is_null() {
        return EINVAL;
    }
    let observed = (*cond).seq.load(Ordering::Acquire);
    pthread_mutex_unlock(mutex);
    loop {
        if (*cond).seq.load(Ordering::Acquire) != observed {
            pthread_mutex_lock(mutex);
            return 0;
        }
        let mut now = crate::time::TimeSpec::default();
        if crate::time::clock_gettime(crate::time::CLOCK_REALTIME as i32, &mut now) != 0 {
            pthread_mutex_lock(mutex);
            return EINVAL;
        }
        if now.tv_sec > (*abstime).tv_sec
            || (now.tv_sec == (*abstime).tv_sec && now.tv_nsec >= (*abstime).tv_nsec)
        {
            pthread_mutex_lock(mutex);
            return ETIMEDOUT;
        }
        let delay = crate::time::TimeSpec { tv_sec: 0, tv_nsec: 1_000_000 };
        let _ = crate::time::nanosleep(&delay, core::ptr::null_mut());
    }
}

/// Будит один ожидающий поток
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_cond_signal(cond: *mut PthreadCond) -> i32 {
    if cond.is_null() {
        return EINVAL;
    }
    (*cond).seq.fetch_add(1, Ordering::Release);
    futex_wake(&(*cond).seq);
    0
}

/// Будит все ожидающие потоки
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_cond_broadcast(cond: *mut PthreadCond) -> i32 {
    pthread_cond_signal(cond)
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_condattr_init(attr: *mut PthreadCondAttr) -> i32 {
    if attr.is_null() { return EINVAL; }
    (*attr).pshared = 0;
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_condattr_destroy(_attr: *mut PthreadCondAttr) -> i32 { 0 }

const RWLOCK_WRITER: u32 = 0x8000_0000;

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_rwlock_init(rwlock: *mut PthreadRwlock, _attr: *const PthreadRwlockAttr) -> i32 {
    if rwlock.is_null() { return EINVAL; }
    (*rwlock).state.store(0, Ordering::Release);
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_rwlock_destroy(_rwlock: *mut PthreadRwlock) -> i32 { 0 }

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_rwlock_rdlock(rwlock: *mut PthreadRwlock) -> i32 {
    if rwlock.is_null() { return EINVAL; }
    loop {
        let state = (*rwlock).state.load(Ordering::Acquire);
        if state & RWLOCK_WRITER == 0
            && (*rwlock)
                .state
                .compare_exchange(state, state + 1, Ordering::Acquire, Ordering::Relaxed)
                .is_ok()
        {
            return 0;
        }
        futex_wait(&(*rwlock).state, state);
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_rwlock_tryrdlock(rwlock: *mut PthreadRwlock) -> i32 {
    if rwlock.is_null() { return EINVAL; }
    let state = (*rwlock).state.load(Ordering::Acquire);
    if state & RWLOCK_WRITER == 0
        && (*rwlock)
            .state
            .compare_exchange(state, state + 1, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
    {
        0
    } else {
        EAGAIN
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_rwlock_wrlock(rwlock: *mut PthreadRwlock) -> i32 {
    if rwlock.is_null() { return EINVAL; }
    loop {
        if (*rwlock)
            .state
            .compare_exchange(0, RWLOCK_WRITER, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
        {
            return 0;
        }
        futex_wait(&(*rwlock).state, (*rwlock).state.load(Ordering::Acquire));
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_rwlock_trywrlock(rwlock: *mut PthreadRwlock) -> i32 {
    if rwlock.is_null() { return EINVAL; }
    if (*rwlock)
        .state
        .compare_exchange(0, RWLOCK_WRITER, Ordering::Acquire, Ordering::Relaxed)
        .is_ok()
    {
        0
    } else {
        EAGAIN
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_rwlock_unlock(rwlock: *mut PthreadRwlock) -> i32 {
    if rwlock.is_null() { return EINVAL; }
    let state = (*rwlock).state.load(Ordering::Acquire);
    let next = if state & RWLOCK_WRITER != 0 {
        0
    } else if state > 0 {
        state - 1
    } else {
        return EINVAL;
    };
    (*rwlock).state.store(next, Ordering::Release);
    futex_wake(&(*rwlock).state);
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_rwlockattr_init(attr: *mut PthreadRwlockAttr) -> i32 {
    if attr.is_null() { return EINVAL; }
    (*attr).pshared = 0;
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_rwlockattr_destroy(_attr: *mut PthreadRwlockAttr) -> i32 { 0 }

/// Однократно выполняет инициализацию
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_once(
    once_control: *mut PthreadOnce,
    init_routine: Option<extern "C" fn()>,
) -> i32 {
    if once_control.is_null() || init_routine.is_none() {
        return EINVAL;
    }
    if (*once_control)
        .state
        .compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed)
        .is_ok()
    {
        init_routine.unwrap()();
        (*once_control).state.store(2, Ordering::Release);
        futex_wake(&(*once_control).state);
    } else {
        while (*once_control).state.load(Ordering::Acquire) != 2 {
            futex_wait(&(*once_control).state, 1);
        }
    }
    0
}

/// Создаёт ключ потоковых данных
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_key_create(
    key: *mut u32,
    destructor: Option<extern "C" fn(*mut u8)>,
) -> i32 {
    if key.is_null() {
        return EINVAL;
    }
    for i in 0..MAX_KEYS {
        if !KEY_USED[i] {
            KEY_USED[i] = true;
            KEY_VALUES[i] = 0;
            KEY_DTORS[i] = destructor;
            *key = i as u32;
            return 0;
        }
    }
    EAGAIN
}

/// Удаляет ключ потоковых данных
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_key_delete(key: u32) -> i32 {
    if key as usize >= MAX_KEYS || !KEY_USED[key as usize] {
        return EINVAL;
    }
    KEY_USED[key as usize] = false;
    KEY_VALUES[key as usize] = 0;
    KEY_DTORS[key as usize] = None;
    0
}

/// Возвращает значение потоковых данных
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_getspecific(key: u32) -> *mut u8 {
    if key as usize >= MAX_KEYS {
        return core::ptr::null_mut();
    }
    KEY_VALUES[key as usize] as *mut u8
}

/// Устанавливает значение потоковых данных
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_setspecific(key: u32, value: *const u8) -> i32 {
    if key as usize >= MAX_KEYS || !KEY_USED[key as usize] {
        return EINVAL;
    }
    KEY_VALUES[key as usize] = value as usize;
    0
}

/// Реализация pthread_sigmask совпадает с sigprocmask
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_sigmask(how: i32, set: *const u64, oldset: *mut u64) -> i32 {
    crate::signal::sigprocmask(how, set, oldset)
}
