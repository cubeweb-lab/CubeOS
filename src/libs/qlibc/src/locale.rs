// Поддержка локалей (locale.h). CubeOS использует только C/POSIX локаль.
// Редактировал: CubeDev

/// Структура денежных и числовых соглашений (C-локаль)
#[repr(C)]
pub struct Lconv {
    pub decimal_point: *mut u8,
    pub thousands_sep: *mut u8,
    pub grouping: *mut u8,
    pub int_curr_symbol: *mut u8,
    pub currency_symbol: *mut u8,
    pub mon_decimal_point: *mut u8,
    pub mon_thousands_sep: *mut u8,
    pub mon_grouping: *mut u8,
    pub positive_sign: *mut u8,
    pub negative_sign: *mut u8,
    pub int_frac_digits: i8,
    pub frac_digits: i8,
    pub p_cs_precedes: i8,
    pub p_sep_by_space: i8,
    pub n_cs_precedes: i8,
    pub n_sep_by_space: i8,
    pub p_sign_posn: i8,
    pub n_sign_posn: i8,
}

static mut C_LOCALE: [u8; 2] = [b'C', 0];
static mut EMPTY: [u8; 1] = [0];
static mut DOT: [u8; 2] = [b'.', 0];
static mut MINUS: [u8; 2] = [b'-', 0];

static mut CONV: Lconv = Lconv {
    decimal_point: core::ptr::null_mut(),
    thousands_sep: core::ptr::null_mut(),
    grouping: core::ptr::null_mut(),
    int_curr_symbol: core::ptr::null_mut(),
    currency_symbol: core::ptr::null_mut(),
    mon_decimal_point: core::ptr::null_mut(),
    mon_thousands_sep: core::ptr::null_mut(),
    mon_grouping: core::ptr::null_mut(),
    positive_sign: core::ptr::null_mut(),
    negative_sign: core::ptr::null_mut(),
    int_frac_digits: 127,
    frac_digits: 127,
    p_cs_precedes: 127,
    p_sep_by_space: 127,
    n_cs_precedes: 127,
    n_sep_by_space: 127,
    p_sign_posn: 127,
    n_sign_posn: 127,
};

/// Устанавливает локаль; поддерживается только "C" и "POSIX"
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn setlocale(_category: i32, locale: *const u8) -> *mut u8 {
    if locale.is_null() {
        return C_LOCALE.as_mut_ptr();
    }
    let mut i = 0;
    let mut empty = true;
    while *locale.add(i) != 0 {
        empty = false;
        i += 1;
    }
    // "" означает локаль из окружения; в CubeOS это C.
    if empty {
        return C_LOCALE.as_mut_ptr();
    }
    let is_c = (*locale == b'C' || *locale == b'c') && *locale.add(1) == 0;
    let is_posix = {
        let want = b"POSIX\0";
        let mut k = 0;
        let mut ok = true;
        while k < 5 {
            if *locale.add(k) != want[k] {
                ok = false;
                break;
            }
            k += 1;
        }
        ok && *locale.add(5) == 0
    };
    if is_c || is_posix {
        C_LOCALE.as_mut_ptr()
    } else {
        core::ptr::null_mut()
    }
}

/// Возвращает числовые и денежные соглашения C-локали
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn localeconv() -> *mut Lconv {
    CONV.decimal_point = DOT.as_mut_ptr();
    CONV.thousands_sep = EMPTY.as_mut_ptr();
    CONV.grouping = EMPTY.as_mut_ptr();
    CONV.int_curr_symbol = EMPTY.as_mut_ptr();
    CONV.currency_symbol = EMPTY.as_mut_ptr();
    CONV.mon_decimal_point = EMPTY.as_mut_ptr();
    CONV.mon_thousands_sep = EMPTY.as_mut_ptr();
    CONV.mon_grouping = EMPTY.as_mut_ptr();
    CONV.positive_sign = EMPTY.as_mut_ptr();
    CONV.negative_sign = MINUS.as_mut_ptr();
    &mut CONV as *mut Lconv
}
