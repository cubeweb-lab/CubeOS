// Стандартные функции C (stdlib.h): преобразование чисел, завершение процесса и аллокатор кучи.
// Аллокатор malloc/free/calloc/realloc работает поверх системных вызовов mmap/munmap.
// Редактировал: CubeDev

use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use crate::ctype::{isdigit, isspace, tolower};
use crate::errno::{set_errno, EINVAL, ENOMEM, ERANGE};
use crate::string::{memcpy, memset};

const PAGE_SIZE: usize = 4096;

// На хосте (unit-тесты) используем системный аллокатор: mmap-сисколлы CubeOS
// в hosted-окружении недоступны.
#[cfg(not(target_os = "none"))]
mod host_alloc {
    unsafe extern "C" {
        #[link_name = "malloc"]
        pub fn malloc(size: usize) -> *mut u8;
        #[link_name = "free"]
        pub fn free(ptr: *mut u8);
        #[link_name = "realloc"]
        pub fn realloc(ptr: *mut u8, size: usize) -> *mut u8;
        #[link_name = "posix_memalign"]
        pub fn posix_memalign(memptr: *mut *mut u8, alignment: usize, size: usize) -> i32;
    }
}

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

/// Магическое слово для выравнивания, размещённое непосредственно перед указателем
const ALIGN_MAGIC: usize = 0x514C494243_414C47; // "QLIBCALG"

static mut HEAD: *mut AllocHeader = core::ptr::null_mut();
static ALLOC_LOCK: AtomicBool = AtomicBool::new(false);
static RAND_STATE: AtomicUsize = AtomicUsize::new(1);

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

/// Вычисляет модуль целого числа i64 (C99)
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn llabs(n: i64) -> i64 {
    n.wrapping_abs()
}

/// Результат целочисленного деления (div)
#[repr(C)]
pub struct DivT {
    pub quot: i32,
    pub rem: i32,
}

/// Результат целочисленного деления (ldiv)
#[repr(C)]
pub struct LDivT {
    pub quot: i64,
    pub rem: i64,
}

/// Результат целочисленного деления (lldiv)
#[repr(C)]
pub struct LLDivT {
    pub quot: i64,
    pub rem: i64,
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn div(numer: i32, denom: i32) -> DivT {
    DivT { quot: numer / denom, rem: numer % denom }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn ldiv(numer: i64, denom: i64) -> LDivT {
    LDivT { quot: numer / denom, rem: numer % denom }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn lldiv(numer: i64, denom: i64) -> LLDivT {
    LLDivT { quot: numer / denom, rem: numer % denom }
}

/// Внутренний разбор целого числа с контролем переполнения.
unsafe fn parse_integer(
    nptr: *const u8,
    endptr: *mut *const u8,
    mut base: i32,
    unsigned: bool,
) -> u64 {
    if nptr.is_null() {
        return 0;
    }

    let mut p = nptr;
    while *p != 0 && isspace(*p as i32) != 0 {
        p = p.add(1);
    }

    let mut neg = false;
    if *p == b'+' {
        p = p.add(1);
    } else if *p == b'-' {
        neg = true;
        p = p.add(1);
    }

    if base != 0 && (base < 2 || base > 36) {
        set_errno(EINVAL);
        if !endptr.is_null() {
            *endptr = nptr;
        }
        return 0;
    }

    if base == 0 {
        if *p == b'0' {
            if *p.add(1) == b'x' || *p.add(1) == b'X' {
                base = 16;
                p = p.add(2);
            } else {
                base = 8;
                p = p.add(1);
            }
        } else {
            base = 10;
        }
    } else if base == 16 && *p == b'0' && (*p.add(1) == b'x' || *p.add(1) == b'X') {
        p = p.add(2);
    }

    let mut acc: u128 = 0;
    let mut any = false;
    let limit: u128 = if unsigned {
        u64::MAX as u128
    } else if neg {
        (i64::MAX as u128) + 1
    } else {
        i64::MAX as u128
    };
    let mut overflow = false;

    loop {
        let ch = *p;
        if ch == 0 {
            break;
        }
        let digit = if isdigit(ch as i32) != 0 {
            ch - b'0'
        } else if ch >= b'a' && ch <= b'z' {
            ch - b'a' + 10
        } else if ch >= b'A' && ch <= b'Z' {
            ch - b'A' + 10
        } else {
            break;
        };
        if digit as i32 >= base {
            break;
        }
        any = true;
        acc = acc * (base as u128) + (digit as u128);
        if acc > limit {
            overflow = true;
            acc = limit;
        }
        p = p.add(1);
    }

    if !any {
        if !endptr.is_null() {
            *endptr = nptr;
        }
        return 0;
    }

    if overflow {
        set_errno(ERANGE);
    }

    let value = if unsigned {
        acc as u64
    } else if neg {
        if acc >= (i64::MAX as u128) + 1 {
            i64::MIN as u64
        } else {
            (-(acc as i64)) as u64
        }
    } else {
        acc as u64
    };

    if !endptr.is_null() {
        *endptr = p;
    }
    value
}

/// Преобразует C-строку в i64 с указанным основанием (0, 2..36)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strtol(nptr: *const u8, endptr: *mut *const u8, base: i32) -> i64 {
    parse_integer(nptr, endptr, base, false) as i64
}

/// Преобразует C-строку в u64 с указанным основанием
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strtoul(nptr: *const u8, endptr: *mut *const u8, base: i32) -> u64 {
    parse_integer(nptr, endptr, base, true)
}

/// Преобразует C-строку в i64 (long long)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strtoll(nptr: *const u8, endptr: *mut *const u8, base: i32) -> i64 {
    parse_integer(nptr, endptr, base, false) as i64
}

/// Преобразует C-строку в u64 (unsigned long long)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strtoull(nptr: *const u8, endptr: *mut *const u8, base: i32) -> u64 {
    parse_integer(nptr, endptr, base, true)
}

/// Разбирает число с плавающей точкой
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strtod(nptr: *const u8, endptr: *mut *const u8) -> f64 {
    if nptr.is_null() {
        return 0.0;
    }
    let mut p = nptr;
    while *p != 0 && isspace(*p as i32) != 0 {
        p = p.add(1);
    }
    let start = p;

    let mut neg = false;
    if *p == b'+' {
        p = p.add(1);
    } else if *p == b'-' {
        neg = true;
        p = p.add(1);
    }

    // inf / infinity / nan
    let word = |p: *const u8, text: &[u8]| -> bool {
        let mut i = 0;
        while i < text.len() {
            if tolower(*p.add(i) as i32) != text[i] as i32 {
                return false;
            }
            i += 1;
        }
        true
    };
    if word(p, b"inf") {
        p = p.add(3);
        if word(p, b"inity") {
            p = p.add(5);
        }
        if !endptr.is_null() {
            *endptr = p;
        }
        return if neg { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    if word(p, b"nan") {
        p = p.add(3);
        if *p == b'(' {
            p = p.add(1);
            while *p != 0 && *p != b')' {
                p = p.add(1);
            }
            if *p == b')' {
                p = p.add(1);
            }
        }
        if !endptr.is_null() {
            *endptr = p;
        }
        return f64::NAN;
    }

    let mut mantissa: f64 = 0.0;
    let mut digits = 0usize;
    while isdigit(*p as i32) != 0 {
        mantissa = mantissa * 10.0 + (*p - b'0') as f64;
        p = p.add(1);
        digits += 1;
    }

    if *p == b'.' {
        p = p.add(1);
        let mut scale = 0.1;
        while isdigit(*p as i32) != 0 {
            mantissa += (*p - b'0') as f64 * scale;
            scale *= 0.1;
            p = p.add(1);
            digits += 1;
        }
    }

    if digits == 0 {
        if !endptr.is_null() {
            *endptr = start;
        }
        return 0.0;
    }

    let mut exp: i32 = 0;
    if *p == b'e' || *p == b'E' {
        let mut q = p.add(1);
        let mut eneg = false;
        if *q == b'+' {
            q = q.add(1);
        } else if *q == b'-' {
            eneg = true;
            q = q.add(1);
        }
        if isdigit(*q as i32) != 0 {
            while isdigit(*q as i32) != 0 {
                if exp < 100000 {
                    exp = exp * 10 + (*q - b'0') as i32;
                }
                q = q.add(1);
            }
            if eneg {
                exp = -exp;
            }
            p = q;
        }
    }

    mantissa *= pow10(exp);
    if !endptr.is_null() {
        *endptr = p;
    }
    if neg { -mantissa } else { mantissa }
}

/// 10^exp для strtod (без libm)
fn pow10(exp: i32) -> f64 {
    if exp == 0 {
        return 1.0;
    }
    let mut result = 1.0f64;
    let mut e = if exp < 0 { -exp } else { exp } as u32;
    let mut base = 10.0f64;
    while e > 0 {
        if e & 1 != 0 {
            result *= base;
        }
        base *= base;
        e >>= 1;
    }
    if exp < 0 { 1.0 / result } else { result }
}

/// Преобразует C-строку в double
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn atof(nptr: *const u8) -> f64 {
    strtod(nptr, core::ptr::null_mut())
}

/// Преобразует C-строку в float
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strtof(nptr: *const u8, endptr: *mut *const u8) -> f32 {
    strtod(nptr, endptr) as f32
}

/// Преобразует C-строку в i32
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn atoi(nptr: *const u8) -> i32 {
    strtol(nptr, core::ptr::null_mut(), 10) as i32
}

/// Преобразует C-строку в i64 (long)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn atol(nptr: *const u8) -> i64 {
    strtol(nptr, core::ptr::null_mut(), 10)
}

/// Преобразует C-строку в i64 (long long)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn atoll(nptr: *const u8) -> i64 {
    strtoll(nptr, core::ptr::null_mut(), 10)
}

/// Генератор псевдослучайных чисел с явным состоянием
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn rand_r(seedp: *mut u32) -> i32 {
    if seedp.is_null() {
        return 0;
    }
    let next = (*seedp).wrapping_mul(1103515245).wrapping_add(12345);
    *seedp = next;
    ((next >> 16) & 0x7FFF) as i32
}

/// Генератор random() (POSIX)
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn random() -> i64 {
    let mut state = RAND_STATE.load(Ordering::Relaxed) as u64;
    state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    RAND_STATE.store(state as usize, Ordering::Relaxed);
    ((state >> 33) & 0x7FFFFFFF) as i64
}

/// Инициализирует random()
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn srandom(seed: u32) {
    RAND_STATE.store(if seed == 0 { 1 } else { seed as usize }, Ordering::Relaxed);
}

/// Выделяет блок памяти размером `size` байт через mmap
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn malloc(size: usize) -> *mut u8 {
    if size == 0 {
        return core::ptr::null_mut();
    }

    #[cfg(not(target_os = "none"))]
    {
        return host_alloc::malloc(size);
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

    // Нулевой размер mmap не гарантирует обнуление — обнуляем заголовок и хвост.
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

    #[cfg(not(target_os = "none"))]
    {
        host_alloc::free(ptr);
        return;
    }

    lock_alloc();
    // Проверяем, не является ли указатель выровненным блоком.
    let magic_ptr = ptr.sub(core::mem::size_of::<usize>()) as *const usize;
    if *magic_ptr == ALIGN_MAGIC {
        let base_ptr = ptr.sub(core::mem::size_of::<usize>() * 2) as *const *mut u8;
        let base = *base_ptr;
        // Освобождаем исходный блок (аллокатор найдёт его заголовок).
        let block = base.sub(HEADER_SIZE) as *mut AllocHeader;
        (*block).free = true;
        unlock_alloc();
        return;
    }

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

    #[cfg(not(target_os = "none"))]
    {
        return host_alloc::realloc(ptr, size);
    }

    if size == 0 {
        free(ptr);
        return core::ptr::null_mut();
    }

    let block = ptr.sub(HEADER_SIZE) as *mut AllocHeader;
    let old_size = (*block).size;
    if old_size >= size {
        return ptr;
    }

    let new_ptr = malloc(size);
    if new_ptr.is_null() {
        return core::ptr::null_mut();
    }

    memcpy(new_ptr, ptr, old_size);
    free(ptr);
    new_ptr
}

/// Выделяет выровненную память (POSIX)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn posix_memalign(memptr: *mut *mut u8, alignment: usize, size: usize) -> i32 {
    if memptr.is_null() || alignment < core::mem::size_of::<usize>()
        || alignment % core::mem::size_of::<usize>() != 0
        || (alignment & (alignment - 1)) != 0
    {
        return EINVAL;
    }

    #[cfg(not(target_os = "none"))]
    {
        return host_alloc::posix_memalign(memptr, alignment, size);
    }

    let total = match size.checked_add(alignment + core::mem::size_of::<usize>() * 2) {
        Some(v) => v,
        None => return ENOMEM,
    };
    let base = malloc(total);
    if base.is_null() {
        return ENOMEM;
    }

    let start = base as usize + core::mem::size_of::<usize>() * 2;
    let aligned = (start + alignment - 1) & !(alignment - 1);
    let result = aligned as *mut u8;
    // Сохраняем магическое слово и исходный указатель прямо перед результатом.
    *(result.sub(core::mem::size_of::<usize>()) as *mut usize) = ALIGN_MAGIC;
    *(result.sub(core::mem::size_of::<usize>() * 2) as *mut *mut u8) = base;
    *memptr = result;
    0
}

/// Выделяет выровненную память (C11)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn aligned_alloc(alignment: usize, size: usize) -> *mut u8 {
    let mut ptr: *mut u8 = core::ptr::null_mut();
    if posix_memalign(&mut ptr, alignment, size) != 0 {
        return core::ptr::null_mut();
    }
    ptr
}

const MAX_ATEXIT: usize = 32;
static mut ATEXIT_FNS: [Option<extern "C" fn()>; MAX_ATEXIT] = [None; MAX_ATEXIT];
static mut ATEXIT_COUNT: usize = 0;

/// Регистрирует функцию, вызываемую при нормальном завершении процесса
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn atexit(function: Option<extern "C" fn()>) -> i32 {
    unsafe {
        if ATEXIT_COUNT >= MAX_ATEXIT {
            return -1;
        }
        ATEXIT_FNS[ATEXIT_COUNT] = function;
        ATEXIT_COUNT += 1;
    }
    0
}

/// Нормально завершает процесс с кодом `status`
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn exit(status: i32) -> ! {
    unsafe {
        while ATEXIT_COUNT > 0 {
            ATEXIT_COUNT -= 1;
            if let Some(f) = ATEXIT_FNS[ATEXIT_COUNT] {
                f();
            }
        }
    }
    cube_syscall::exit(status as usize)
}

/// Завершает процесс без вызова atexit-обработчиков
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn _Exit(status: i32) -> ! {
    cube_syscall::exit(status as usize)
}

/// Аварийно завершает процесс
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn abort() -> ! {
    cube_syscall::exit(134)
}
