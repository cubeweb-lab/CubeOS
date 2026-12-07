// Базовые примитивы потоков и синхронизации (pthread.h) поверх clone и futex.
// Редактировал: CubeDev

use core::sync::atomic::{AtomicU32, Ordering};
use crate::errno::{set_errno, EINVAL, ENOMEM};
use crate::stdlib::malloc;

pub type PthreadT = usize;

const THREAD_STACK_SIZE: usize = 16384;

/// Мьютекс POSIX поверх атомарного слова и futex
/// Редактировал: CubeDev
#[repr(C)]
pub struct PthreadMutex {
    state: AtomicU32,
}

impl PthreadMutex {
    pub const fn new() -> Self {
        Self {
            state: AtomicU32::new(0),
        }
    }
}


/// Создаёт новый поток выполнения, разделяющий адресное пространство процесса
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_create(
    thread: *mut PthreadT,
    entry: extern "C" fn(*mut u8) -> *mut u8,
) -> i32 {
    if thread.is_null() {
        return EINVAL;
    }

    let stack = malloc(THREAD_STACK_SIZE);
    if stack.is_null() {
        set_errno(ENOMEM);
        return ENOMEM;
    }

    let stack_top = (stack as usize) + THREAD_STACK_SIZE;
    let tid = cube_syscall::clone(entry as usize, stack_top);
    if tid < 0 {
        crate::stdlib::free(stack);
        return (-tid) as i32;
    }

    *thread = tid as PthreadT;
    0
}


/// Инициализирует мьютекс
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_mutex_init(mutex: *mut PthreadMutex) -> i32 {
    if mutex.is_null() {
        return EINVAL;
    }

    (*mutex).state.store(0, Ordering::Release);
    0
}


/// Захватывает мьютекс, при занятости ожидает через futex
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_mutex_lock(mutex: *mut PthreadMutex) -> i32 {
    if mutex.is_null() {
        return EINVAL;
    }

    while (*mutex)
        .state
        .compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        let _ = cube_syscall::futex(&(*mutex).state as *const AtomicU32 as *const u32, 0, 1);
    }

    0
}


/// Освобождает мьютекс и пробуждает ожидающий поток через futex
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pthread_mutex_unlock(mutex: *mut PthreadMutex) -> i32 {
    if mutex.is_null() {
        return EINVAL;
    }

    (*mutex).state.store(0, Ordering::Release);
    let _ = cube_syscall::futex(&(*mutex).state as *const AtomicU32 as *const u32, 1, 1);
    0
}
