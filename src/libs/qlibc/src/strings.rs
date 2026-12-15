// BSD-совместимые строковые функции (strings.h) и регистронезависимое сравнение.
// Редактировал: CubeDev

use crate::ctype::tolower;

/// Сравнивает два блока памяти (BSD)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn bcmp(s1: *const u8, s2: *const u8, n: usize) -> i32 {
    crate::string::memcmp(s1, s2, n)
}

/// Копирует блок памяти, допуская перекрытие (BSD)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn bcopy(src: *const u8, dest: *mut u8, n: usize) {
    crate::string::memmove(dest, src, n);
}

/// Обнуляет блок памяти (BSD)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn bzero(s: *mut u8, n: usize) {
    crate::string::memset(s, 0, n);
}

/// Возвращает позицию первого установленного бита (1-based) или 0
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn ffs(i: i32) -> i32 {
    if i == 0 {
        return 0;
    }
    (i.trailing_zeros() + 1) as i32
}

/// Ищет первое вхождение символа (BSD-имя strchr)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn index(s: *const u8, c: i32) -> *mut u8 {
    crate::string::strchr(s, c) as *mut u8
}

/// Ищет последнее вхождение символа (BSD-имя strrchr)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn rindex(s: *const u8, c: i32) -> *mut u8 {
    crate::string::strrchr(s, c) as *mut u8
}

/// Сравнивает строки без учёта регистра
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strcasecmp(s1: *const u8, s2: *const u8) -> i32 {
    let mut i = 0;
    loop {
        let a = tolower(*s1.add(i) as i32);
        let b = tolower(*s2.add(i) as i32);
        if a != b || a == 0 {
            return a - b;
        }
        i += 1;
    }
}

/// Сравнивает не более `n` байт без учёта регистра
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strncasecmp(s1: *const u8, s2: *const u8, n: usize) -> i32 {
    let mut i = 0;
    while i < n {
        let a = tolower(*s1.add(i) as i32);
        let b = tolower(*s2.add(i) as i32);
        if a != b || a == 0 {
            return a - b;
        }
        i += 1;
    }
    0
}
