// Широкие символы и преобразования кодировок (wchar.h).
// CubeOS использует UTF-8 как многобайтовую кодировку и Unicode code points как wchar_t.
// Редактировал: CubeDev

use crate::errno::{set_errno, EILSEQ};

#[repr(C)]
pub struct MbState {
    pub __count: i32,
    pub __value: u32,
}

const EILSEQ_VAL: i32 = EILSEQ;

/// Декодирует один UTF-8 символ; возвращает (code point, длина) или None
fn utf8_decode(s: *const u8, n: usize) -> Option<(u32, usize)> {
    if n == 0 {
        return None;
    }
    let b0 = unsafe { *s };
    if b0 < 0x80 {
        return Some((b0 as u32, 1));
    }
    let (len, mut value) = if b0 & 0xE0 == 0xC0 {
        (2, (b0 & 0x1F) as u32)
    } else if b0 & 0xF0 == 0xE0 {
        (3, (b0 & 0x0F) as u32)
    } else if b0 & 0xF8 == 0xF0 {
        (4, (b0 & 0x07) as u32)
    } else {
        return None;
    };
    if n < len {
        return None;
    }
    for i in 1..len {
        let b = unsafe { *s.add(i) };
        if b & 0xC0 != 0x80 {
            return None;
        }
        value = (value << 6) | (b & 0x3F) as u32;
    }
    // Отбрасываем overlong-последовательности и суррогаты.
    let min = match len {
        2 => 0x80,
        3 => 0x800,
        _ => 0x10000,
    };
    if value < min || value > 0x10FFFF || (0xD800..=0xDFFF).contains(&value) {
        return None;
    }
    Some((value, len))
}

/// Кодирует code point в UTF-8; возвращает длину или 0 при ошибке
fn utf8_encode(wc: u32, out: *mut u8) -> usize {
    if wc <= 0x7F {
        unsafe { *out = wc as u8 };
        1
    } else if wc <= 0x7FF {
        unsafe {
            *out = 0xC0 | (wc >> 6) as u8;
            *out.add(1) = 0x80 | (wc & 0x3F) as u8;
        }
        2
    } else if wc <= 0xFFFF {
        if (0xD800..=0xDFFF).contains(&wc) {
            return 0;
        }
        unsafe {
            *out = 0xE0 | (wc >> 12) as u8;
            *out.add(1) = 0x80 | ((wc >> 6) & 0x3F) as u8;
            *out.add(2) = 0x80 | (wc & 0x3F) as u8;
        }
        3
    } else if wc <= 0x10FFFF {
        unsafe {
            *out = 0xF0 | (wc >> 18) as u8;
            *out.add(1) = 0x80 | ((wc >> 12) & 0x3F) as u8;
            *out.add(2) = 0x80 | ((wc >> 6) & 0x3F) as u8;
            *out.add(3) = 0x80 | (wc & 0x3F) as u8;
        }
        4
    } else {
        0
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcslen(s: *const u32) -> usize {
    let mut n = 0;
    while *s.add(n) != 0 {
        n += 1;
    }
    n
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcsnlen(s: *const u32, maxlen: usize) -> usize {
    let mut n = 0;
    while n < maxlen && *s.add(n) != 0 {
        n += 1;
    }
    n
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcscpy(dst: *mut u32, src: *const u32) -> *mut u32 {
    let mut i = 0;
    loop {
        let c = *src.add(i);
        *dst.add(i) = c;
        if c == 0 {
            break;
        }
        i += 1;
    }
    dst
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcsncpy(dst: *mut u32, src: *const u32, n: usize) -> *mut u32 {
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

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcscat(dst: *mut u32, src: *const u32) -> *mut u32 {
    let base = wcslen(dst);
    wcscpy(dst.add(base), src);
    dst
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcsncat(dst: *mut u32, src: *const u32, n: usize) -> *mut u32 {
    let base = wcslen(dst);
    let mut i = 0;
    while i < n && *src.add(i) != 0 {
        *dst.add(base + i) = *src.add(i);
        i += 1;
    }
    *dst.add(base + i) = 0;
    dst
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcscmp(s1: *const u32, s2: *const u32) -> i32 {
    let mut i = 0;
    loop {
        let a = *s1.add(i);
        let b = *s2.add(i);
        if a != b || a == 0 {
            return if a < b { -1 } else if a > b { 1 } else { 0 };
        }
        i += 1;
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcsncmp(s1: *const u32, s2: *const u32, n: usize) -> i32 {
    let mut i = 0;
    while i < n {
        let a = *s1.add(i);
        let b = *s2.add(i);
        if a != b || a == 0 {
            return if a < b { -1 } else if a > b { 1 } else { 0 };
        }
        i += 1;
    }
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcschr(s: *const u32, c: u32) -> *mut u32 {
    let mut i = 0;
    loop {
        let ch = *s.add(i);
        if ch == c {
            return s.add(i) as *mut u32;
        }
        if ch == 0 {
            return core::ptr::null_mut();
        }
        i += 1;
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcsrchr(s: *const u32, c: u32) -> *mut u32 {
    let mut last: *mut u32 = core::ptr::null_mut();
    let mut i = 0;
    loop {
        let ch = *s.add(i);
        if ch == c {
            last = s.add(i) as *mut u32;
        }
        if ch == 0 {
            return last;
        }
        i += 1;
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcsstr(haystack: *const u32, needle: *const u32) -> *mut u32 {
    if *needle == 0 {
        return haystack as *mut u32;
    }
    let nlen = wcslen(needle);
    let mut p = haystack;
    while *p != 0 {
        if wcsncmp(p, needle, nlen) == 0 {
            return p as *mut u32;
        }
        p = p.add(1);
    }
    core::ptr::null_mut()
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcsspn(s: *const u32, accept: *const u32) -> usize {
    let mut n = 0;
    while *s.add(n) != 0 && wcschr(accept, *s.add(n)).is_null() == false {
        n += 1;
    }
    n
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcscspn(s: *const u32, reject: *const u32) -> usize {
    let mut n = 0;
    while *s.add(n) != 0 && wcschr(reject, *s.add(n)).is_null() {
        n += 1;
    }
    n
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcspbrk(s: *const u32, accept: *const u32) -> *mut u32 {
    let mut p = s;
    while *p != 0 {
        if wcschr(accept, *p).is_null() == false {
            return p as *mut u32;
        }
        p = p.add(1);
    }
    core::ptr::null_mut()
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcstok(
    str: *mut u32,
    delim: *const u32,
    saveptr: *mut *mut u32,
) -> *mut u32 {
    if saveptr.is_null() {
        return core::ptr::null_mut();
    }
    let mut s = if str.is_null() { *saveptr } else { str };
    if s.is_null() {
        return core::ptr::null_mut();
    }
    while *s != 0 && wcschr(delim, *s).is_null() == false {
        s = s.add(1);
    }
    if *s == 0 {
        *saveptr = core::ptr::null_mut();
        return core::ptr::null_mut();
    }
    let start = s;
    while *s != 0 {
        if wcschr(delim, *s).is_null() == false {
            *s = 0;
            *saveptr = s.add(1);
            return start;
        }
        s = s.add(1);
    }
    *saveptr = core::ptr::null_mut();
    start
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wmemcpy(dst: *mut u32, src: *const u32, n: usize) -> *mut u32 {
    for i in 0..n {
        *dst.add(i) = *src.add(i);
    }
    dst
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wmemmove(dst: *mut u32, src: *const u32, n: usize) -> *mut u32 {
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

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wmemset(dst: *mut u32, c: u32, n: usize) -> *mut u32 {
    for i in 0..n {
        *dst.add(i) = c;
    }
    dst
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wmemcmp(s1: *const u32, s2: *const u32, n: usize) -> i32 {
    for i in 0..n {
        let a = *s1.add(i);
        let b = *s2.add(i);
        if a != b {
            return if a < b { -1 } else { 1 };
        }
    }
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wmemchr(s: *const u32, c: u32, n: usize) -> *mut u32 {
    for i in 0..n {
        if *s.add(i) == c {
            return s.add(i) as *mut u32;
        }
    }
    core::ptr::null_mut()
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn btowc(c: i32) -> u32 {
    if (0..=0x7F).contains(&c) { c as u32 } else { u32::MAX }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn wctob(c: u32) -> i32 {
    if c <= 0x7F { c as i32 } else { -1 }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn mbsinit(ps: *const MbState) -> i32 {
    if ps.is_null() || (*ps).__count == 0 { 1 } else { 0 }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn mbrlen(s: *const u8, n: usize, ps: *mut MbState) -> usize {
    let mut local = MbState { __count: 0, __value: 0 };
    let state = if ps.is_null() { &mut local } else { &mut *ps };
    mbrtowc(core::ptr::null_mut(), s, n, state)
}

/// Декодирует многобайтовый символ в широкий
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn mbrtowc(
    pwc: *mut u32,
    s: *const u8,
    n: usize,
    ps: *mut MbState,
) -> usize {
    if !ps.is_null() {
        (*ps).__count = 0;
    }
    if s.is_null() {
        if !ps.is_null() {
            (*ps).__value = 0;
        }
        return 0;
    }
    if n == 0 {
        return usize::MAX - 1; // (size_t)-2
    }
    let b0 = *s;
    let expected = if b0 < 0x80 { 1 }
        else if b0 & 0xE0 == 0xC0 { 2 }
        else if b0 & 0xF0 == 0xE0 { 3 }
        else if b0 & 0xF8 == 0xF0 { 4 }
        else { set_errno(EILSEQ_VAL); return usize::MAX; };
    if n < expected {
        return usize::MAX - 1;
    }
    match utf8_decode(s, n) {
        Some((wc, len)) => {
            if !pwc.is_null() {
                *pwc = wc;
            }
            if wc == 0 { 0 } else { len }
        }
        None => {
            set_errno(EILSEQ_VAL);
            usize::MAX
        }
    }
}

/// Кодирует широкий символ в многобайтовую последовательность
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcrtomb(s: *mut u8, wc: u32, ps: *mut MbState) -> usize {
    if !ps.is_null() {
        (*ps).__count = 0;
    }
    if s.is_null() {
        let mut tmp = [0u8; 4];
        return utf8_encode(0, tmp.as_mut_ptr());
    }
    let len = utf8_encode(wc, s);
    if len == 0 {
        set_errno(EILSEQ_VAL);
        usize::MAX
    } else {
        len
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn mbsrtowcs(
    dst: *mut u32,
    src: *mut *const u8,
    len: usize,
    ps: *mut MbState,
) -> usize {
    if src.is_null() || (*src).is_null() {
        return 0;
    }
    let mut p = *src;
    let mut out = 0usize;
    let mut state = MbState { __count: 0, __value: 0 };
    let st = if ps.is_null() { &mut state as *mut MbState } else { ps };

    while *p != 0 {
        if out + 1 >= len {
            if !dst.is_null() {
                *dst.add(out) = 0;
            }
            *src = p;
            return out;
        }
        let mut wc = 0u32;
        let r = mbrtowc(&mut wc, p, 4, st);
        if r == usize::MAX || r == usize::MAX - 1 {
            return usize::MAX;
        }
        p = p.add(r);
        if !dst.is_null() {
            *dst.add(out) = wc;
        }
        out += 1;
        if r == 0 {
            break;
        }
    }
    if !dst.is_null() {
        *dst.add(out) = 0;
    }
    *src = core::ptr::null();
    out
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcsrtombs(
    dst: *mut u8,
    src: *mut *const u32,
    len: usize,
    ps: *mut MbState,
) -> usize {
    if src.is_null() || (*src).is_null() {
        return 0;
    }
    let mut p = *src;
    let mut out = 0usize;
    let mut state = MbState { __count: 0, __value: 0 };
    let st = if ps.is_null() { &mut state as *mut MbState } else { ps };

    while *p != 0 {
        let mut tmp = [0u8; 4];
        let n = wcrtomb(tmp.as_mut_ptr(), *p, st);
        if n == usize::MAX {
            return usize::MAX;
        }
        if !dst.is_null() {
            if out + n >= len {
                *dst.add(out) = 0;
                *src = p;
                return out;
            }
            for i in 0..n {
                *dst.add(out + i) = tmp[i];
            }
        }
        out += n;
        p = p.add(1);
    }
    if !dst.is_null() {
        if out >= len {
            return usize::MAX;
        }
        *dst.add(out) = 0;
    }
    *src = core::ptr::null();
    out
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn mbstowcs(dst: *mut u32, src: *const u8, len: usize) -> usize {
    let mut p = src;
    mbsrtowcs(dst, &mut p, len, core::ptr::null_mut())
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcstombs(dst: *mut u8, src: *const u32, len: usize) -> usize {
    let mut p = src;
    wcsrtombs(dst, &mut p, len, core::ptr::null_mut())
}

unsafe fn wide_to_narrow(src: *const u32, buf: *mut u8, cap: usize) -> usize {
    let mut n = 0;
    while n + 1 < cap && *src.add(n) != 0 {
        let c = *src.add(n);
        if c > 0x7F {
            break;
        }
        *buf.add(n) = c as u8;
        n += 1;
    }
    *buf.add(n) = 0;
    n
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcstol(nptr: *const u32, endptr: *mut *mut u32, base: i32) -> i64 {
    let mut buf = [0u8; 256];
    let n = wide_to_narrow(nptr, buf.as_mut_ptr(), buf.len());
    let mut end: *const u8 = core::ptr::null();
    let value = crate::stdlib::strtol(buf.as_ptr(), &mut end, base);
    if !endptr.is_null() {
        if end.is_null() {
            *endptr = core::ptr::null_mut();
        } else {
            *endptr = nptr.add(end as usize - buf.as_ptr() as usize) as *mut u32;
        }
    }
    let _ = n;
    value
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcstoul(nptr: *const u32, endptr: *mut *mut u32, base: i32) -> u64 {
    let mut buf = [0u8; 256];
    let mut end: *const u8 = core::ptr::null();
    wide_to_narrow(nptr, buf.as_mut_ptr(), buf.len());
    let value = crate::stdlib::strtoul(buf.as_ptr(), &mut end, base);
    if !endptr.is_null() {
        *endptr = nptr.add(end as usize - buf.as_ptr() as usize) as *mut u32;
    }
    value
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wcstod(nptr: *const u32, endptr: *mut *mut u32) -> f64 {
    let mut buf = [0u8; 256];
    let mut end: *const u8 = core::ptr::null();
    wide_to_narrow(nptr, buf.as_mut_ptr(), buf.len());
    let value = crate::stdlib::strtod(buf.as_ptr(), &mut end);
    if !endptr.is_null() {
        *endptr = nptr.add(end as usize - buf.as_ptr() as usize) as *mut u32;
    }
    value
}
