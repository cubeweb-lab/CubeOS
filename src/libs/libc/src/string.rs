// Функции работы со строками и блоками памяти (string.h).
// На целевой архитектуре x86_64-unknown-none экспортируются с C-именами.
// Редактировал: CubeDev

/// Вычисляет длину C-строки до нулевого байта
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strlen(s: *const u8) -> usize {
    let mut len = 0;
    while *s.add(len) != 0 {
        len += 1;
    }
    len
}


/// Вычисляет длину C-строки, но не более `maxlen`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strnlen(s: *const u8, maxlen: usize) -> usize {
    let mut len = 0;
    while len < maxlen && *s.add(len) != 0 {
        len += 1;
    }
    len
}


/// Сравнивает две C-строки побайтово
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strcmp(s1: *const u8, s2: *const u8) -> i32 {
    let mut i = 0;
    loop {
        let a = *s1.add(i);
        let b = *s2.add(i);
        if a != b || a == 0 {
            return (a as i32) - (b as i32);
        }
        i += 1;
    }
}


/// Сравнивает не более `n` байт двух C-строк
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strncmp(s1: *const u8, s2: *const u8, n: usize) -> i32 {
    for i in 0..n {
        let a = *s1.add(i);
        let b = *s2.add(i);
        if a != b || a == 0 {
            return (a as i32) - (b as i32);
        }
    }
    0
}


/// Копирует C-строку из `src` в `dst`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strcpy(dst: *mut u8, src: *const u8) -> *mut u8 {
    let mut i = 0;
    loop {
        let b = *src.add(i);
        *dst.add(i) = b;
        if b == 0 {
            break;
        }
        i += 1;
    }
    dst
}


/// Копирует не более `n` байт C-строки из `src` в `dst`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strncpy(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    let mut i = 0;
    while i < n && *src.add(i) != 0 {
        *dst.add(i) = *src.add(i);
        i += 1;
    }
    while i < n {
        *dst.add(i) = 0;
        i += 1;
    }
    dst
}


/// Дописывает C-строку `src` в конец `dst`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strcat(dst: *mut u8, src: *const u8) -> *mut u8 {
    let base = strlen(dst);
    strcpy(dst.add(base), src);
    dst
}


/// Ищет первое вхождение символа `c` в C-строке `s`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strchr(s: *const u8, c: i32) -> *const u8 {
    let target = c as u8;
    let mut i = 0;
    loop {
        let ch = *s.add(i);
        if ch == target {
            return s.add(i);
        }
        if ch == 0 {
            return core::ptr::null();
        }
        i += 1;
    }
}


/// Ищет последнее вхождение символа `c` в C-строке `s`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strrchr(s: *const u8, c: i32) -> *const u8 {
    let target = c as u8;
    let mut last: *const u8 = core::ptr::null();
    let mut i = 0;
    loop {
        let ch = *s.add(i);
        if ch == target {
            last = s.add(i);
        }
        if ch == 0 {
            return last;
        }
        i += 1;
    }
}


/// Копирует `n` байт из `src` в `dst` (области не должны пересекаться)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn memcpy(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    for i in 0..n {
        *dst.add(i) = *src.add(i);
    }
    dst
}


/// Копирует `n` байт из `src` в `dst` с учётом возможного перекрытия областей
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn memmove(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    if (dst as usize) <= (src as usize) {
        for i in 0..n {
            *dst.add(i) = *src.add(i);
        }
    } else {
        for i in (0..n).rev() {
            *dst.add(i) = *src.add(i);
        }
    }
    dst
}


/// Заполняет `n` байт по адресу `dst` значением `c`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn memset(dst: *mut u8, c: i32, n: usize) -> *mut u8 {
    let val = c as u8;
    for i in 0..n {
        *dst.add(i) = val;
    }
    dst
}


/// Сравнивает `n` байт двух областей памяти
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn memcmp(s1: *const u8, s2: *const u8, n: usize) -> i32 {
    for i in 0..n {
        let a = *s1.add(i);
        let b = *s2.add(i);
        if a != b {
            return (a as i32) - (b as i32);
        }
    }
    0
}


/// Ищет байт `c` в первых `n` байтах области `s`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn memchr(s: *const u8, c: i32, n: usize) -> *const u8 {
    let target = c as u8;
    for i in 0..n {
        if *s.add(i) == target {
            return s.add(i);
        }
    }
    core::ptr::null()
}
