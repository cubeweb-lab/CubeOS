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


/// Дописывает не более `n` символов строки `src` в конец `dst`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strncat(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    let base = strlen(dst);
    let mut i = 0;
    while i < n && *src.add(i) != 0 {
        *dst.add(base + i) = *src.add(i);
        i += 1;
    }
    *dst.add(base + i) = 0;
    dst
}


/// Сравнивает строки в текущей локали (C-локаль: побайтово)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strcoll(s1: *const u8, s2: *const u8) -> i32 {
    strcmp(s1, s2)
}


/// Преобразует строку для сравнения в текущей локали
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strxfrm(dest: *mut u8, src: *const u8, n: usize) -> usize {
    let len = strlen(src);
    if n > 0 {
        let copy = if len < n - 1 { len } else { n - 1 };
        for i in 0..copy {
            *dest.add(i) = *src.add(i);
        }
        *dest.add(copy) = 0;
    }
    len
}


static mut STRTOK_SAVE: *mut u8 = core::ptr::null_mut();


/// Разбивает строку на токены (нереентерабельный вариант)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strtok(str: *mut u8, delim: *const u8) -> *mut u8 {
    strtok_r(str, delim, &mut STRTOK_SAVE as *mut *mut u8)
}


/// Разбивает строку на токены с явным указателем состояния
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strtok_r(str: *mut u8, delim: *const u8, saveptr: *mut *mut u8) -> *mut u8 {
    if saveptr.is_null() {
        return core::ptr::null_mut();
    }
    let mut s = if str.is_null() { *saveptr } else { str };
    if s.is_null() {
        return core::ptr::null_mut();
    }
    // Пропускаем ведущие разделители.
    while *s != 0 && memchr(delim, *s as i32, strlen(delim)).is_null() == false {
        s = s.add(1);
    }
    if *s == 0 {
        *saveptr = core::ptr::null_mut();
        return core::ptr::null_mut();
    }
    let start = s;
    while *s != 0 {
        if memchr(delim, *s as i32, strlen(delim)).is_null() == false {
            *s = 0;
            *saveptr = s.add(1);
            return start;
        }
        s = s.add(1);
    }
    *saveptr = core::ptr::null_mut();
    start
}


/// Разбивает строку на токены с явным указателем состояния
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strsep(stringp: *mut *mut u8, delim: *const u8) -> *mut u8 {
    if stringp.is_null() || (*stringp).is_null() {
        return core::ptr::null_mut();
    }
    let start = *stringp;
    let mut p = start;
    while *p != 0 {
        if strchr(delim, *p as i32).is_null() == false {
            *p = 0;
            *stringp = p.add(1);
            return start;
        }
        p = p.add(1);
    }
    *stringp = core::ptr::null_mut();
    start
}


/// Возвращает описание ошибки `errnum`
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn strerror(errnum: i32) -> *mut u8 {
    // Строки статически размещены в rodata; C-API требует char*.
    const MESSAGES: [(&[u8], i32); 29] = [
        (b"Success\0", 0),
        (b"Operation not permitted\0", 1),
        (b"No such file or directory\0", 2),
        (b"No such process\0", 3),
        (b"Interrupted system call\0", 4),
        (b"I/O error\0", 5),
        (b"No such device or address\0", 6),
        (b"Argument list too long\0", 7),
        (b"Exec format error\0", 8),
        (b"Bad file descriptor\0", 9),
        (b"No child processes\0", 10),
        (b"Resource temporarily unavailable\0", 11),
        (b"Cannot allocate memory\0", 12),
        (b"Permission denied\0", 13),
        (b"Bad address\0", 14),
        (b"Device or resource busy\0", 16),
        (b"File exists\0", 17),
        (b"Invalid cross-device link\0", 18),
        (b"No such device\0", 19),
        (b"Not a directory\0", 20),
        (b"Is a directory\0", 21),
        (b"Invalid argument\0", 22),
        (b"Too many open files in system\0", 23),
        (b"Too many open files\0", 24),
        (b"Inappropriate ioctl for device\0", 25),
        (b"No space left on device\0", 28),
        (b"Broken pipe\0", 32),
        (b"Numerical result out of range\0", 34),
        (b"Function not implemented\0", 38),
    ];
    for (text, code) in MESSAGES.iter() {
        if *code == errnum {
            return text.as_ptr() as *mut u8;
        }
    }
    b"Unknown error\0".as_ptr() as *mut u8
}


/// Реентерабельная версия strerror_r (XSI)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strerror_r(errnum: i32, buf: *mut u8, buflen: usize) -> i32 {
    if buf.is_null() || buflen == 0 {
        return 22; // EINVAL
    }
    let msg = strerror(errnum);
    let mut i = 0;
    while *msg.add(i) != 0 && i + 1 < buflen {
        *buf.add(i) = *msg.add(i);
        i += 1;
    }
    *buf.add(i) = 0;
    0
}


/// Возвращает описание сигнала `sig`
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn strsignal(sig: i32) -> *mut u8 {
    let text: &'static [u8] = match sig {
        1 => b"Hangup\0",
        2 => b"Interrupt\0",
        3 => b"Quit\0",
        4 => b"Illegal instruction\0",
        5 => b"Trace/breakpoint trap\0",
        6 => b"Aborted\0",
        7 => b"Bus error\0",
        8 => b"Floating point exception\0",
        9 => b"Killed\0",
        10 => b"User defined signal 1\0",
        11 => b"Segmentation fault\0",
        12 => b"User defined signal 2\0",
        13 => b"Broken pipe\0",
        14 => b"Alarm clock\0",
        15 => b"Terminated\0",
        17 => b"Child exited\0",
        18 => b"Continued\0",
        19 => b"Stopped (signal)\0",
        20 => b"Stopped\0",
        28 => b"Window changed\0",
        _ => b"Unknown signal\0",
    };
    text.as_ptr() as *mut u8
}


/// Копирует до `n` байт из `src` в `dst`, останавливаясь после байта `c`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn memccpy(dst: *mut u8, src: *const u8, c: i32, n: usize) -> *mut u8 {
    let stop = c as u8;
    for i in 0..n {
        let b = *src.add(i);
        *dst.add(i) = b;
        if b == stop {
            return dst.add(i + 1);
        }
    }
    core::ptr::null_mut()
}


/// Ищет последнее вхождение байта `c` в первых `n` байтах `s`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn memrchr(s: *const u8, c: i32, n: usize) -> *mut u8 {
    let target = c as u8;
    let mut i = n;
    while i > 0 {
        i -= 1;
        if *s.add(i) == target {
            return s.add(i) as *mut u8;
        }
    }
    core::ptr::null_mut()
}


/// Ищет подстроку в блоке памяти
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn memmem(
    haystack: *const u8,
    haystacklen: usize,
    needle: *const u8,
    needlelen: usize,
) -> *mut u8 {
    if needlelen == 0 {
        return haystack as *mut u8;
    }
    if haystacklen < needlelen {
        return core::ptr::null_mut();
    }
    let mut i = 0;
    while i + needlelen <= haystacklen {
        if memcmp(haystack.add(i), needle, needlelen) == 0 {
            return haystack.add(i) as *mut u8;
        }
        i += 1;
    }
    core::ptr::null_mut()
}


/// Регистронезависимый поиск подстроки
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strcasestr(haystack: *const u8, needle: *const u8) -> *mut u8 {
    if *needle == 0 {
        return haystack as *mut u8;
    }
    let nlen = strlen(needle);
    let mut p = haystack;
    while *p != 0 {
        let mut i = 0;
        while i < nlen {
            let a = *p.add(i);
            if a == 0 || crate::ctype::tolower(a as i32) != crate::ctype::tolower(*needle.add(i) as i32) {
                break;
            }
            i += 1;
        }
        if i == nlen {
            return p as *mut u8;
        }
        p = p.add(1);
    }
    core::ptr::null_mut()
}
