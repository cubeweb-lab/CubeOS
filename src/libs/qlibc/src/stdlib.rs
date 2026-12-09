// Стандартные функции C (stdlib.h): преобразование чисел, завершение процесса и аллокатор кучи.
// Аллокатор malloc/free/calloc/realloc работает поверх системных вызовов mmap/munmap.
// Редактировал: CubeDev

use core::sync::atomic::{AtomicBool, Ordering};
use crate::ctype::{isdigit, isspace};
use crate::errno::{set_errno, ENOMEM};
use crate::string::{memcpy, memset};

const PAGE_SIZE: usize = 4096;

/// Заголовок блока памяти в списке свободных/занятых блоков аллокатора
/// Редактировал: CubeDev
#[repr(C)]
struct AllocHeader {
    size: usize,
    mmap_size: usize,
    free: bool,
    next: *mut AllocHeader,
}

const HEADER_SIZE: usize = (core::mem::size_of::<AllocHeader>() + 15) & !15;

static mut HEAD: *mut AllocHeader = core::ptr::null_mut();
static ALLOC_LOCK: AtomicBool = AtomicBool::new(false);


/// Захватывает простой спинлок аллокатора
#[inline]
fn lock_alloc() {
    while ALLOC_LOCK.swap(true, Ordering::Acquire) {
        core::hint::spin_loop();
    }
}


/// Освобождает спинлок аллокатора
#[inline]
fn unlock_alloc() {
    ALLOC_LOCK.store(false, Ordering::Release);
}


/// Вычисляет модуль целого числа i32
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn abs(n: i32) -> i32 {
    n.wrapping_abs()
}


/// Вычисляет модуль целого числа i64
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn labs(n: i64) -> i64 {
    n.wrapping_abs()
}


/// Преобразует C-строку в число i64 с указанным основанием (0, 2..36)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strtol(nptr: *const u8, endptr: *mut *const u8, mut base: i32) -> i64 {
    if nptr.is_null() {
        return 0;
    }

    let mut i = 0;
    while isspace(*nptr.add(i) as i32) != 0 {
        i += 1;
    }

    let mut neg = false;
    if *nptr.add(i) == b'-' {
        neg = true;
        i += 1;
    } else if *nptr.add(i) == b'+' {
        i += 1;
    }

    // Автоопределение основания системы счисления при base == 0
    if base == 0 {
        if *nptr.add(i) == b'0' {
            if *nptr.add(i + 1) == b'x' || *nptr.add(i + 1) == b'X' {
                base = 16;
                i += 2;
            } else {
                base = 8;
                i += 1;
            }
        } else {
            base = 10;
        }
    } else if base == 16 && *nptr.add(i) == b'0'
        && (*nptr.add(i + 1) == b'x' || *nptr.add(i + 1) == b'X')
    {
        i += 2;
    }

    let mut acc: i64 = 0;
    while *nptr.add(i) != 0 {
        let ch = *nptr.add(i);
        let digit = if isdigit(ch as i32) != 0 {
            (ch - b'0') as i32
        } else if ch >= b'a' && ch <= b'z' {
            (ch - b'a' + 10) as i32
        } else if ch >= b'A' && ch <= b'Z' {
            (ch - b'A' + 10) as i32
        } else {
            break;
        };

        if digit >= base {
            break;
        }

        acc = acc.wrapping_mul(base as i64).wrapping_add(digit as i64);
        i += 1;
    }

    if !endptr.is_null() {
        *endptr = nptr.add(i);
    }

    if neg { -acc } else { acc }
}


/// Преобразует C-строку в i32
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn atoi(nptr: *const u8) -> i32 {
    strtol(nptr, core::ptr::null_mut(), 10) as i32
}


/// Преобразует C-строку в i64
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn atol(nptr: *const u8) -> i64 {
    strtol(nptr, core::ptr::null_mut(), 10)
}


/// Выделяет блок памяти размером `size` байт через mmap
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn malloc(size: usize) -> *mut u8 {
    if size == 0 {
        return core::ptr::null_mut();
    }

    let aligned_size = (size + 15) & !15;
    lock_alloc();

    // Ищем подходящий свободный блок в списке
    let mut cur = HEAD;
    while !cur.is_null() {
        if (*cur).free && (*cur).size >= aligned_size {
            (*cur).free = false;
            unlock_alloc();
            return (cur as *mut u8).add(HEADER_SIZE);
        }
        cur = (*cur).next;
    }

    // Запрашиваем новые страницы у ядра через mmap
    let total = HEADER_SIZE + aligned_size;
    let map_len = (total + PAGE_SIZE - 1) & !(PAGE_SIZE - 1);
    let prot = cube_syscall::PROT_READ | cube_syscall::PROT_WRITE;
    let flags = cube_syscall::MAP_PRIVATE | cube_syscall::MAP_ANONYMOUS;
    let addr = cube_syscall::mmap(0, map_len, prot, flags, -1);

    if addr < 0 {
        unlock_alloc();
        set_errno(ENOMEM);
        return core::ptr::null_mut();
    }

    let block = addr as *mut AllocHeader;
    (*block).size = map_len - HEADER_SIZE;
    (*block).mmap_size = map_len;
    (*block).free = false;
    (*block).next = HEAD;
    HEAD = block;

    unlock_alloc();
    (block as *mut u8).add(HEADER_SIZE)
}


/// Освобождает ранее выделенный блок памяти
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn free(ptr: *mut u8) {
    if ptr.is_null() {
        return;
    }

    lock_alloc();
    let block = ptr.sub(HEADER_SIZE) as *mut AllocHeader;
    (*block).free = true;
    unlock_alloc();
}


/// Выделяет и обнуляет массив из `nmemb` элементов по `size` байт
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn calloc(nmemb: usize, size: usize) -> *mut u8 {
    let total = match nmemb.checked_mul(size) {
        Some(v) => v,
        None => {
            set_errno(ENOMEM);
            return core::ptr::null_mut();
        }
    };

    let ptr = malloc(total);
    if !ptr.is_null() {
        memset(ptr, 0, total);
    }
    ptr
}


/// Изменяет размер ранее выделенного блока памяти
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn realloc(ptr: *mut u8, size: usize) -> *mut u8 {
    if ptr.is_null() {
        return malloc(size);
    }

    if size == 0 {
        free(ptr);
        return core::ptr::null_mut();
    }

    let block = ptr.sub(HEADER_SIZE) as *mut AllocHeader;
    if (*block).size >= size {
        return ptr;
    }

    let new_ptr = malloc(size);
    if new_ptr.is_null() {
        return core::ptr::null_mut();
    }

    memcpy(new_ptr, ptr, (*block).size);
    free(ptr);
    new_ptr
}


/// Нормально завершает процесс с кодом `status`
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn exit(status: i32) -> ! {
    cube_syscall::exit(status as usize)
}


/// Аварийно завершает процесс
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn abort() -> ! {
    cube_syscall::exit(134)
}
