// Функции классификации широких символов (wctype.h), ASCII/Unicode-подмножество.
// Редактировал: CubeDev

use crate::ctype::{isalnum, isalpha, isblank, iscntrl, isdigit, isgraph,
                   islower, isprint, ispunct, isspace, isupper, isxdigit,
                   tolower, toupper};

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn iswalnum(wc: u32) -> i32 {
    if wc <= 0x7F { isalnum(wc as i32) } else { 0 }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn iswalpha(wc: u32) -> i32 {
    if wc <= 0x7F { isalpha(wc as i32) } else { 0 }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn iswblank(wc: u32) -> i32 {
    if wc <= 0x7F { isblank(wc as i32) } else { 0 }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn iswcntrl(wc: u32) -> i32 {
    if wc <= 0x7F { iscntrl(wc as i32) } else { 0 }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn iswdigit(wc: u32) -> i32 {
    if wc <= 0x7F { isdigit(wc as i32) } else { 0 }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn iswgraph(wc: u32) -> i32 {
    if wc <= 0x7F { isgraph(wc as i32) } else { 1 }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn iswlower(wc: u32) -> i32 {
    if wc <= 0x7F { islower(wc as i32) } else { 0 }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn iswprint(wc: u32) -> i32 {
    if wc <= 0x7F { isprint(wc as i32) } else { 1 }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn iswpunct(wc: u32) -> i32 {
    if wc <= 0x7F { ispunct(wc as i32) } else { 0 }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn iswspace(wc: u32) -> i32 {
    if wc <= 0x7F { isspace(wc as i32) } else { 0 }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn iswupper(wc: u32) -> i32 {
    if wc <= 0x7F { isupper(wc as i32) } else { 0 }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn iswxdigit(wc: u32) -> i32 {
    if wc <= 0x7F { isxdigit(wc as i32) } else { 0 }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn towlower(wc: u32) -> u32 {
    if wc <= 0x7F { tolower(wc as i32) as u32 } else { wc }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn towupper(wc: u32) -> u32 {
    if wc <= 0x7F { toupper(wc as i32) as u32 } else { wc }
}

// Идентификаторы классов wctype()
pub const WCTYPE_ALNUM: u32  = 1;
pub const WCTYPE_ALPHA: u32  = 2;
pub const WCTYPE_BLANK: u32  = 3;
pub const WCTYPE_CNTRL: u32  = 4;
pub const WCTYPE_DIGIT: u32  = 5;
pub const WCTYPE_GRAPH: u32  = 6;
pub const WCTYPE_LOWER: u32  = 7;
pub const WCTYPE_PRINT: u32  = 8;
pub const WCTYPE_PUNCT: u32  = 9;
pub const WCTYPE_SPACE: u32  = 10;
pub const WCTYPE_UPPER: u32  = 11;
pub const WCTYPE_XDIGIT: u32 = 12;

fn ascii_eq(a: *const u8, b: &[u8]) -> bool {
    let mut i = 0;
    while i < b.len() {
        if unsafe { *a.add(i) } != b[i] {
            return false;
        }
        i += 1;
    }
    unsafe { *a.add(b.len()) == 0 }
}

/// Возвращает идентификатор класса символов по имени
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wctype(property: *const u8) -> u32 {
    if property.is_null() {
        return 0;
    }
    if ascii_eq(property, b"alnum") { WCTYPE_ALNUM }
    else if ascii_eq(property, b"alpha") { WCTYPE_ALPHA }
    else if ascii_eq(property, b"blank") { WCTYPE_BLANK }
    else if ascii_eq(property, b"cntrl") { WCTYPE_CNTRL }
    else if ascii_eq(property, b"digit") { WCTYPE_DIGIT }
    else if ascii_eq(property, b"graph") { WCTYPE_GRAPH }
    else if ascii_eq(property, b"lower") { WCTYPE_LOWER }
    else if ascii_eq(property, b"print") { WCTYPE_PRINT }
    else if ascii_eq(property, b"punct") { WCTYPE_PUNCT }
    else if ascii_eq(property, b"space") { WCTYPE_SPACE }
    else if ascii_eq(property, b"upper") { WCTYPE_UPPER }
    else if ascii_eq(property, b"xdigit") { WCTYPE_XDIGIT }
    else { 0 }
}

/// Проверяет принадлежность широкого символа классу
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn iswctype(wc: u32, desc: u32) -> i32 {
    match desc {
        WCTYPE_ALNUM => iswalnum(wc),
        WCTYPE_ALPHA => iswalpha(wc),
        WCTYPE_BLANK => iswblank(wc),
        WCTYPE_CNTRL => iswcntrl(wc),
        WCTYPE_DIGIT => iswdigit(wc),
        WCTYPE_GRAPH => iswgraph(wc),
        WCTYPE_LOWER => iswlower(wc),
        WCTYPE_PRINT => iswprint(wc),
        WCTYPE_PUNCT => iswpunct(wc),
        WCTYPE_SPACE => iswspace(wc),
        WCTYPE_UPPER => iswupper(wc),
        WCTYPE_XDIGIT => iswxdigit(wc),
        _ => 0,
    }
}

/// Возвращает идентификатор преобразования регистра
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn wctrans(property: *const u8) -> *const i32 {
    if property.is_null() {
        return core::ptr::null();
    }
    if ascii_eq(property, b"tolower") {
        &WCTRANS_LOWER as *const i32
    } else if ascii_eq(property, b"toupper") {
        &WCTRANS_UPPER as *const i32
    } else {
        core::ptr::null()
    }
}

static WCTRANS_LOWER: i32 = 1;
static WCTRANS_UPPER: i32 = 2;

/// Применяет преобразование регистра
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn towctrans(wc: u32, desc: *const i32) -> u32 {
    if desc == core::ptr::null() {
        return wc;
    }
    match unsafe { *desc } {
        1 => towlower(wc),
        2 => towupper(wc),
        _ => wc,
    }
}
