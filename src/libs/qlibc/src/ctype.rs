// Функции классификации и преобразования ASCII-символов (ctype.h).
// Редактировал: CubeDev

#[inline]
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn isdigit(c: i32) -> i32 {
    ((c >= b'0' as i32) && (c <= b'9' as i32)) as i32
}

#[inline]
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn isupper(c: i32) -> i32 {
    ((c >= b'A' as i32) && (c <= b'Z' as i32)) as i32
}

#[inline]
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn islower(c: i32) -> i32 {
    ((c >= b'a' as i32) && (c <= b'z' as i32)) as i32
}

#[inline]
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn isalpha(c: i32) -> i32 {
    (isupper(c) != 0 || islower(c) != 0) as i32
}

#[inline]
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn isalnum(c: i32) -> i32 {
    (isalpha(c) != 0 || isdigit(c) != 0) as i32
}

#[inline]
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn isxdigit(c: i32) -> i32 {
    (isdigit(c) != 0
        || (c >= b'a' as i32 && c <= b'f' as i32)
        || (c >= b'A' as i32 && c <= b'F' as i32)) as i32
}

#[inline]
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn isspace(c: i32) -> i32 {
    matches!(c as u8, b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C) as i32
}

#[inline]
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn isprint(c: i32) -> i32 {
    (c >= 0x20 && c <= 0x7E) as i32
}

#[inline]
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn isgraph(c: i32) -> i32 {
    (c > 0x20 && c <= 0x7E) as i32
}

#[inline]
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn isblank(c: i32) -> i32 {
    (c == b' ' as i32 || c == b'\t' as i32) as i32
}

#[inline]
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn ispunct(c: i32) -> i32 {
    (isgraph(c) != 0 && isalnum(c) == 0) as i32
}

#[inline]
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn isascii(c: i32) -> i32 {
    ((0..=0x7F).contains(&c)) as i32
}

#[inline]
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn toascii(c: i32) -> i32 {
    c & 0x7F
}

#[inline]
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn iscntrl(c: i32) -> i32 {
    ((c >= 0 && c < 0x20) || c == 0x7F) as i32
}

#[inline]
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn tolower(c: i32) -> i32 {
    if isupper(c) != 0 { c + 32 } else { c }
}

#[inline]
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn toupper(c: i32) -> i32 {
    if islower(c) != 0 { c - 32 } else { c }
}
