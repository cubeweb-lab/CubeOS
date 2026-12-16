// Функции работы со временем и часами (time.h).
// Редактировал: CubeDev

use crate::errno::{check_syscall, set_errno, EFAULT, EINVAL};
use crate::ctype::tolower;
use core::sync::atomic::{AtomicI64, Ordering};

pub use cube_syscall::{TimeSpec, CLOCK_MONOTONIC, CLOCK_REALTIME};

// Поправка реального времени, заданная через clock_settime/settimeofday.
// Ядро CubeOS не имеет сисколла установки часов, поэтому смещение хранится в libc.
static REALTIME_OFFSET_SEC: AtomicI64 = AtomicI64::new(0);
static REALTIME_OFFSET_NSEC: AtomicI64 = AtomicI64::new(0);

/// Разница между двумя моментами времени в секундах
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn difftime(time1: i64, time0: i64) -> f64 {
    (time1 - time0) as f64
}

/// Получает текущее время от указанных часов `clk_id`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn clock_gettime(clk_id: i32, tp: *mut TimeSpec) -> i32 {
    if tp.is_null() {
        set_errno(EFAULT);
        return -1;
    }

    let ret = check_syscall(cube_syscall::clock_gettime(clk_id as usize, &mut *tp)) as i32;
    if ret != 0 {
        return ret;
    }

    if clk_id == CLOCK_REALTIME as i32 {
        let off_sec = REALTIME_OFFSET_SEC.load(Ordering::SeqCst);
        let off_nsec = REALTIME_OFFSET_NSEC.load(Ordering::SeqCst);
        if off_sec != 0 || off_nsec != 0 {
            let mut sec = (*tp).tv_sec.wrapping_add(off_sec);
            let mut nsec = (*tp).tv_nsec.wrapping_add(off_nsec);
            if nsec >= 1_000_000_000 {
                nsec -= 1_000_000_000;
                sec = sec.wrapping_add(1);
            } else if nsec < 0 {
                nsec += 1_000_000_000;
                sec = sec.wrapping_sub(1);
            }
            (*tp).tv_sec = sec;
            (*tp).tv_nsec = nsec;
        }
    }
    0
}

/// Возвращает разрешение указанных часов
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn clock_getres(clk_id: i32, res: *mut TimeSpec) -> i32 {
    if res.is_null() {
        set_errno(EFAULT);
        return -1;
    }
    if clk_id != CLOCK_REALTIME as i32 && clk_id != CLOCK_MONOTONIC as i32 {
        set_errno(EINVAL);
        return -1;
    }
    (*res).tv_sec = 0;
    (*res).tv_nsec = 1_000_000;
    0
}

/// Устанавливает системное время (через поправку в libc для CLOCK_REALTIME)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn clock_settime(clk_id: i32, tp: *const TimeSpec) -> i32 {
    if tp.is_null() {
        set_errno(EFAULT);
        return -1;
    }
    if clk_id != CLOCK_REALTIME as i32 {
        set_errno(EINVAL);
        return -1;
    }
    if (*tp).tv_nsec < 0 || (*tp).tv_nsec >= 1_000_000_000 {
        set_errno(EINVAL);
        return -1;
    }

    let mut now = TimeSpec::default();
    if check_syscall(cube_syscall::clock_gettime(CLOCK_REALTIME as usize, &mut now)) != 0 {
        return -1;
    }

    let mut off_sec = (*tp).tv_sec.wrapping_sub(now.tv_sec);
    let mut off_nsec = (*tp).tv_nsec.wrapping_sub(now.tv_nsec);
    if off_nsec < 0 {
        off_nsec += 1_000_000_000;
        off_sec = off_sec.wrapping_sub(1);
    } else if off_nsec >= 1_000_000_000 {
        off_nsec -= 1_000_000_000;
        off_sec = off_sec.wrapping_add(1);
    }
    REALTIME_OFFSET_SEC.store(off_sec, Ordering::SeqCst);
    REALTIME_OFFSET_NSEC.store(off_nsec, Ordering::SeqCst);
    0
}

/// Приостанавливает выполнение на интервал `req`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn nanosleep(req: *const TimeSpec, rem: *mut TimeSpec) -> i32 {
    if req.is_null() {
        set_errno(EFAULT);
        return -1;
    }

    let rem_opt = if rem.is_null() { None } else { Some(&mut *rem) };
    check_syscall(cube_syscall::nanosleep(&*req, rem_opt)) as i32
}

/// Возвращает текущее время в секундах (с начала работы системы)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn time(tloc: *mut i64) -> i64 {
    let mut ts = TimeSpec::default();
    if clock_gettime(CLOCK_REALTIME as i32, &mut ts) != 0 {
        return -1;
    }

    if !tloc.is_null() {
        *tloc = ts.tv_sec;
    }

    ts.tv_sec
}

/// Возвращает время процесса в тиках (POSIX clock())
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn clock() -> i64 {
    let mut ts = TimeSpec::default();
    if clock_gettime(CLOCK_MONOTONIC as i32, &mut ts) != 0 {
        return -1;
    }
    ts.tv_sec * 1_000_000 + ts.tv_nsec / 1000
}

/// Заполняет `struct timespec` текущим временем (C11)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn timespec_get(ts: *mut TimeSpec, base: i32) -> i32 {
    if ts.is_null() || base != 1 {
        return 0;
    }
    if clock_gettime(CLOCK_REALTIME as i32, ts) != 0 {
        return 0;
    }
    base
}

/// Делит с округлением вниз (для отрицательных значений)
#[inline]
fn floor_div(a: i64, b: i64) -> i64 {
    let q = a / b;
    if (a % b != 0) && ((a < 0) != (b < 0)) { q - 1 } else { q }
}

/// Количество дней от 1970-01-01 до указанной даты (proleptic Gregorian)
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Разбивает количество дней с 1970-01-01 на год, месяц и день
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if is_leap_year(year) { 29 } else { 28 },
        _ => 30,
    }
}

const WDAY_NAMES: [&[u8]; 7] = [b"Sun", b"Mon", b"Tue", b"Wed", b"Thu", b"Fri", b"Sat"];
const WDAY_FULL: [&[u8]; 7] = [
    b"Sunday", b"Monday", b"Tuesday", b"Wednesday", b"Thursday", b"Friday", b"Saturday",
];
const MON_NAMES: [&[u8]; 12] = [
    b"Jan", b"Feb", b"Mar", b"Apr", b"May", b"Jun",
    b"Jul", b"Aug", b"Sep", b"Oct", b"Nov", b"Dec",
];
const MON_FULL: [&[u8]; 12] = [
    b"January", b"February", b"March", b"April", b"May", b"June",
    b"July", b"August", b"September", b"October", b"November", b"December",
];

/// Переводит секунды эпохи в struct tm (UTC)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn gmtime_r(timep: *const i64, result: *mut Tm) -> *mut Tm {
    if timep.is_null() || result.is_null() {
        set_errno(EFAULT);
        return core::ptr::null_mut();
    }
    let t = *timep;
    let days = floor_div(t, 86400);
    let secs = t - days * 86400;
    let (year, month, day) = civil_from_days(days);
    let yday = days - days_from_civil(year, 1, 1);

    (*result).tm_sec = (secs % 60) as i32;
    (*result).tm_min = ((secs / 60) % 60) as i32;
    (*result).tm_hour = (secs / 3600) as i32;
    (*result).tm_mday = day as i32;
    (*result).tm_mon = (month - 1) as i32;
    (*result).tm_year = (year - 1900) as i32;
    (*result).tm_wday = ((days + 4) % 7) as i32;
    (*result).tm_yday = yday as i32;
    (*result).tm_isdst = 0;
    result
}

/// Локальное время (часовой пояс не поддерживается — совпадает с UTC)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn localtime_r(timep: *const i64, result: *mut Tm) -> *mut Tm {
    gmtime_r(timep, result)
}

#[repr(C)]
pub struct Tm {
    pub tm_sec: i32,
    pub tm_min: i32,
    pub tm_hour: i32,
    pub tm_mday: i32,
    pub tm_mon: i32,
    pub tm_year: i32,
    pub tm_wday: i32,
    pub tm_yday: i32,
    pub tm_isdst: i32,
}

static mut TM_BUF: Tm = Tm {
    tm_sec: 0, tm_min: 0, tm_hour: 0, tm_mday: 1, tm_mon: 0,
    tm_year: 70, tm_wday: 4, tm_yday: 0, tm_isdst: 0,
};

/// Возвращает статический буфер с временем UTC
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn gmtime(timep: *const i64) -> *mut Tm {
    gmtime_r(timep, &mut TM_BUF as *mut Tm)
}

/// Возвращает статический буфер с локальным временем
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn localtime(timep: *const i64) -> *mut Tm {
    localtime_r(timep, &mut TM_BUF as *mut Tm)
}

/// Преобразует struct tm в секунды эпохи (UTC)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn timegm(tm: *mut Tm) -> i64 {
    if tm.is_null() {
        return -1;
    }
    let year = (*tm).tm_year as i64 + 1900;
    let month = (*tm).tm_mon as i64 + 1;
    let day = (*tm).tm_mday as i64;
    days_from_civil(year, month, day) * 86400
        + (*tm).tm_hour as i64 * 3600
        + (*tm).tm_min as i64 * 60
        + (*tm).tm_sec as i64
}

/// Преобразует struct tm в секунды эпохи (локальное время = UTC)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn mktime(tm: *mut Tm) -> i64 {
    if tm.is_null() {
        return -1;
    }
    // Нормализуем поля, как требует POSIX.
    let year = (*tm).tm_year as i64 + 1900;
    let mut month = (*tm).tm_mon as i64;
    let mut day = (*tm).tm_mday as i64;
    let mut hour = (*tm).tm_hour as i64;
    let mut minute = (*tm).tm_min as i64;
    let mut second = (*tm).tm_sec as i64;

    // Нормализация месяцев
    let year_adj = floor_div(month, 12);
    month -= year_adj * 12;
    let norm_year = year + year_adj;
    // Нормализация дней/часов/минут/секунд через секунды
    day += floor_div(hour, 24);
    hour -= floor_div(hour, 24) * 24;
    minute += floor_div(second, 60);
    second -= floor_div(second, 60) * 60;
    hour += floor_div(minute, 60);
    minute -= floor_div(minute, 60) * 60;

    let seconds = days_from_civil(norm_year, month + 1, 1) * 86400
        + (day - 1) * 86400
        + hour * 3600 + minute * 60 + second;

    // Заполняем нормализованные поля
    let days = floor_div(seconds, 86400);
    let secs = seconds - days * 86400;
    let (y, m, d) = civil_from_days(days);
    (*tm).tm_sec = (secs % 60) as i32;
    (*tm).tm_min = ((secs / 60) % 60) as i32;
    (*tm).tm_hour = (secs / 3600) as i32;
    (*tm).tm_mday = d as i32;
    (*tm).tm_mon = (m - 1) as i32;
    (*tm).tm_year = (y - 1900) as i32;
    (*tm).tm_wday = ((days + 4) % 7) as i32;
    (*tm).tm_yday = (days - days_from_civil(y, 1, 1)) as i32;
    (*tm).tm_isdst = 0;
    seconds
}

unsafe fn write_padded(dst: *mut u8, value: i64, width: usize, pad: u8) -> usize {
    let mut digits = [0u8; 24];
    let mut n = 0;
    let mut v = if value < 0 { 0 } else { value as u64 };
    if value < 0 {
        *dst = b'-';
        return 1 + write_padded(dst.add(1), -value, width.saturating_sub(1), pad);
    }
    if v == 0 {
        digits[0] = b'0';
        n = 1;
    } else {
        while v > 0 {
            digits[n] = b'0' + (v % 10) as u8;
            v /= 10;
            n += 1;
        }
    }
    let mut written = 0;
    while written + n < width {
        *dst.add(written) = pad;
        written += 1;
    }
    let mut i = n;
    while i > 0 {
        i -= 1;
        *dst.add(written) = digits[i];
        written += 1;
    }
    written
}

unsafe fn copy_bytes(dst: *mut u8, src: &[u8]) -> usize {
    let mut i = 0;
    while i < src.len() {
        *dst.add(i) = src[i];
        i += 1;
    }
    src.len()
}

/// Форматирует дату и время по POSIX-строке формата
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strftime(
    s: *mut u8,
    max: usize,
    format: *const u8,
    tm: *const Tm,
) -> usize {
    if s.is_null() || format.is_null() || tm.is_null() || max == 0 {
        return 0;
    }
    let mut out = 0usize;
    let mut p = format;

    macro_rules! put {
        ($byte:expr) => {{
            if out + 1 >= max {
                return 0;
            }
            *s.add(out) = $byte;
            out += 1;
        }};
    }
    macro_rules! put_slice {
        ($slice:expr) => {{
            let sl: &[u8] = $slice;
            if out + sl.len() + 1 > max {
                return 0;
            }
            out += copy_bytes(s.add(out), sl);
        }};
    }

    while *p != 0 {
        if *p != b'%' {
            put!(*p);
            p = p.add(1);
            continue;
        }
        p = p.add(1);
        if *p == 0 {
            break;
        }
        let mut width = 0usize;
        let mut pad = b'0';
        if *p == b'-' {
            pad = 0;
            p = p.add(1);
        }
        while *p >= b'0' && *p <= b'9' {
            width = width * 10 + (*p - b'0') as usize;
            p = p.add(1);
        }
        match *p {
            b'a' => {
                let i = ((*tm).tm_wday.clamp(0, 6)) as usize;
                put_slice!(WDAY_NAMES[i]);
            }
            b'A' => {
                let i = ((*tm).tm_wday.clamp(0, 6)) as usize;
                put_slice!(WDAY_FULL[i]);
            }
            b'b' | b'h' => {
                let i = ((*tm).tm_mon.clamp(0, 11)) as usize;
                put_slice!(MON_NAMES[i]);
            }
            b'B' => {
                let i = ((*tm).tm_mon.clamp(0, 11)) as usize;
                put_slice!(MON_FULL[i]);
            }
            b'c' => {
                let i = ((*tm).tm_wday.clamp(0, 6)) as usize;
                let m = ((*tm).tm_mon.clamp(0, 11)) as usize;
                put_slice!(WDAY_NAMES[i]);
                put!(b' ');
                put_slice!(MON_NAMES[m]);
                put!(b' ');
                out += write_padded(s.add(out), (*tm).tm_mday as i64, 2, b' ');
                put!(b' ');
                out += write_padded(s.add(out), (*tm).tm_hour as i64, 2, b'0');
                put!(b':');
                out += write_padded(s.add(out), (*tm).tm_min as i64, 2, b'0');
                put!(b':');
                out += write_padded(s.add(out), (*tm).tm_sec as i64, 2, b'0');
                put!(b' ');
                out += write_padded(s.add(out), (*tm).tm_year as i64 + 1900, 4, b'0');
            }
            b'C' => {
                out += write_padded(s.add(out), ((*tm).tm_year as i64 + 1900) / 100, 2, b'0');
            }
            b'd' => {
                out += write_padded(s.add(out), (*tm).tm_mday as i64, width.max(2), b'0');
            }
            b'D' => {
                out += write_padded(s.add(out), (*tm).tm_mon as i64 + 1, 2, b'0');
                put!(b'/');
                out += write_padded(s.add(out), (*tm).tm_mday as i64, 2, b'0');
                put!(b'/');
                out += write_padded(s.add(out), ((*tm).tm_year as i64) % 100, 2, b'0');
            }
            b'e' => {
                out += write_padded(s.add(out), (*tm).tm_mday as i64, 2, b' ');
            }
            b'F' => {
                out += write_padded(s.add(out), (*tm).tm_year as i64 + 1900, 4, b'0');
                put!(b'-');
                out += write_padded(s.add(out), (*tm).tm_mon as i64 + 1, 2, b'0');
                put!(b'-');
                out += write_padded(s.add(out), (*tm).tm_mday as i64, 2, b'0');
            }
            b'H' => out += write_padded(s.add(out), (*tm).tm_hour as i64, width.max(2), b'0'),
            b'I' => {
                let mut h = (*tm).tm_hour % 12;
                if h == 0 {
                    h = 12;
                }
                out += write_padded(s.add(out), h as i64, 2, b'0');
            }
            b'j' => out += write_padded(s.add(out), (*tm).tm_yday as i64 + 1, 3, b'0'),
            b'm' => out += write_padded(s.add(out), (*tm).tm_mon as i64 + 1, 2, b'0'),
            b'M' => out += write_padded(s.add(out), (*tm).tm_min as i64, 2, b'0'),
            b'n' => put!(b'\n'),
            b'p' => put_slice!(if (*tm).tm_hour < 12 { b"AM" as &[u8] } else { b"PM" as &[u8] }),
            b'r' => {
                let mut h = (*tm).tm_hour % 12;
                if h == 0 {
                    h = 12;
                }
                out += write_padded(s.add(out), h as i64, 2, b'0');
                put!(b':');
                out += write_padded(s.add(out), (*tm).tm_min as i64, 2, b'0');
                put!(b':');
                out += write_padded(s.add(out), (*tm).tm_sec as i64, 2, b'0');
                put!(b' ');
                put_slice!(if (*tm).tm_hour < 12 { b"AM" as &[u8] } else { b"PM" as &[u8] });
            }
            b'R' => {
                out += write_padded(s.add(out), (*tm).tm_hour as i64, 2, b'0');
                put!(b':');
                out += write_padded(s.add(out), (*tm).tm_min as i64, 2, b'0');
            }
            b'S' => out += write_padded(s.add(out), (*tm).tm_sec as i64, 2, b'0'),
            b't' => put!(b'\t'),
            b'T' => {
                out += write_padded(s.add(out), (*tm).tm_hour as i64, 2, b'0');
                put!(b':');
                out += write_padded(s.add(out), (*tm).tm_min as i64, 2, b'0');
                put!(b':');
                out += write_padded(s.add(out), (*tm).tm_sec as i64, 2, b'0');
            }
            b'u' => {
                let wd = if (*tm).tm_wday == 0 { 7 } else { (*tm).tm_wday };
                out += write_padded(s.add(out), wd as i64, 1, b'0');
            }
            b'U' => {
                let yday = (*tm).tm_yday;
                let wday = (*tm).tm_wday;
                let week = (yday + 7 - wday) / 7;
                out += write_padded(s.add(out), week as i64, 2, b'0');
            }
            b'V' => {
                // ISO 8601: номер недели
                let yday = (*tm).tm_yday;
                let wday = ((*tm).tm_wday + 6) % 7; // понедельник = 0
                let week = (yday - wday + 10) / 7;
                out += write_padded(s.add(out), week as i64, 2, b'0');
            }
            b'w' => out += write_padded(s.add(out), (*tm).tm_wday as i64, 1, b'0'),
            b'W' => {
                let yday = (*tm).tm_yday;
                let wday = ((*tm).tm_wday + 6) % 7;
                let week = (yday + 7 - wday) / 7;
                out += write_padded(s.add(out), week as i64, 2, b'0');
            }
            b'x' => {
                out += write_padded(s.add(out), (*tm).tm_mon as i64 + 1, 2, b'0');
                put!(b'/');
                out += write_padded(s.add(out), (*tm).tm_mday as i64, 2, b'0');
                put!(b'/');
                out += write_padded(s.add(out), ((*tm).tm_year as i64) % 100, 2, b'0');
            }
            b'X' => {
                out += write_padded(s.add(out), (*tm).tm_hour as i64, 2, b'0');
                put!(b':');
                out += write_padded(s.add(out), (*tm).tm_min as i64, 2, b'0');
                put!(b':');
                out += write_padded(s.add(out), (*tm).tm_sec as i64, 2, b'0');
            }
            b'y' => out += write_padded(s.add(out), ((*tm).tm_year as i64) % 100, 2, b'0'),
            b'Y' => out += write_padded(s.add(out), (*tm).tm_year as i64 + 1900, 4, b'0'),
            b'z' => put_slice!(b"+0000"),
            b'Z' => put_slice!(b"UTC"),
            b'%' => put!(b'%'),
            other => {
                put!(b'%');
                put!(other);
            }
        }
        p = p.add(1);
        let _ = pad;
    }

    if out < max {
        *s.add(out) = 0;
        out
    } else {
        0
    }
}

/// Форматирует дату в стиле asctime
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn asctime_r(tm: *const Tm, buf: *mut u8) -> *mut u8 {
    if tm.is_null() || buf.is_null() {
        return core::ptr::null_mut();
    }
    let wd = ((*tm).tm_wday.clamp(0, 6)) as usize;
    let mon = ((*tm).tm_mon.clamp(0, 11)) as usize;
    let mut out = 0usize;
    out += copy_bytes(buf.add(out), WDAY_NAMES[wd]);
    out += copy_bytes(buf.add(out), b" ");
    out += copy_bytes(buf.add(out), MON_NAMES[mon]);
    out += copy_bytes(buf.add(out), b" ");
    out += write_padded(buf.add(out), (*tm).tm_mday as i64, 2, b' ');
    out += copy_bytes(buf.add(out), b" ");
    out += write_padded(buf.add(out), (*tm).tm_hour as i64, 2, b'0');
    out += copy_bytes(buf.add(out), b":");
    out += write_padded(buf.add(out), (*tm).tm_min as i64, 2, b'0');
    out += copy_bytes(buf.add(out), b":");
    out += write_padded(buf.add(out), (*tm).tm_sec as i64, 2, b'0');
    out += copy_bytes(buf.add(out), b" ");
    out += write_padded(buf.add(out), (*tm).tm_year as i64 + 1900, 4, b'0');
    out += copy_bytes(buf.add(out), b"\n");
    *buf.add(out) = 0;
    buf
}

static mut ASC_BUF: [u8; 32] = [0; 32];

/// Возвращает статическую строку с датой
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn asctime(tm: *const Tm) -> *mut u8 {
    asctime_r(tm, ASC_BUF.as_mut_ptr())
}

/// Возвращает строку с локальным временем
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn ctime_r(timep: *const i64, buf: *mut u8) -> *mut u8 {
    let mut tm = Tm {
        tm_sec: 0, tm_min: 0, tm_hour: 0, tm_mday: 1, tm_mon: 0,
        tm_year: 70, tm_wday: 4, tm_yday: 0, tm_isdst: 0,
    };
    if localtime_r(timep, &mut tm).is_null() {
        return core::ptr::null_mut();
    }
    asctime_r(&tm, buf)
}

/// Возвращает статическую строку с локальным временем
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn ctime(timep: *const i64) -> *mut u8 {
    ctime_r(timep, ASC_BUF.as_mut_ptr())
}

unsafe fn parse_uint(p: *mut *const u8, max_digits: usize) -> Option<i64> {
    let mut value = 0i64;
    let mut n = 0;
    while n < max_digits && **p >= b'0' && **p <= b'9' {
        value = value * 10 + (**p - b'0') as i64;
        *p = (*p).add(1);
        n += 1;
    }
    if n == 0 { None } else { Some(value) }
}

/// Разбирает строку даты/времени по формату (подмножество POSIX)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn strptime(s: *const u8, format: *const u8, tm: *mut Tm) -> *mut u8 {
    if s.is_null() || format.is_null() || tm.is_null() {
        return core::ptr::null_mut();
    }
    let mut p = s;
    let mut f = format;

    while *f != 0 {
        if *f != b'%' {
            if *f == b' ' {
                while *p == b' ' || *p == b'\t' {
                    p = p.add(1);
                }
                f = f.add(1);
                continue;
            }
            if *p != *f {
                return core::ptr::null_mut();
            }
            p = p.add(1);
            f = f.add(1);
            continue;
        }
        f = f.add(1);
        match *f {
            b'Y' => {
                match parse_uint(&mut p, 4) {
                    Some(v) => (*tm).tm_year = (v - 1900) as i32,
                    None => return core::ptr::null_mut(),
                }
                // Поддержка 4+ цифр
                while *p >= b'0' && *p <= b'9' {
                    (*tm).tm_year = (*tm).tm_year * 10 + (*p - b'0') as i32;
                    p = p.add(1);
                }
            }
            b'y' => {
                match parse_uint(&mut p, 2) {
                    Some(v) => (*tm).tm_year = (if v < 69 { v + 100 } else { v }) as i32,
                    None => return core::ptr::null_mut(),
                }
            }
            b'm' => match parse_uint(&mut p, 2) {
                Some(v) => (*tm).tm_mon = (v - 1) as i32,
                None => return core::ptr::null_mut(),
            },
            b'd' | b'e' => match parse_uint(&mut p, 2) {
                Some(v) => (*tm).tm_mday = v as i32,
                None => return core::ptr::null_mut(),
            },
            b'H' => match parse_uint(&mut p, 2) {
                Some(v) => (*tm).tm_hour = v as i32,
                None => return core::ptr::null_mut(),
            },
            b'M' => match parse_uint(&mut p, 2) {
                Some(v) => (*tm).tm_min = v as i32,
                None => return core::ptr::null_mut(),
            },
            b'S' => match parse_uint(&mut p, 2) {
                Some(v) => (*tm).tm_sec = v as i32,
                None => return core::ptr::null_mut(),
            },
            b'j' => {
                let _ = parse_uint(&mut p, 3);
            }
            b'a' | b'A' => {
                // Пропускаем название дня недели
                while *p != 0 && (*p as char).is_ascii_alphabetic() {
                    p = p.add(1);
                }
            }
            b'b' | b'B' | b'h' => {
                let mut matched = false;
                for (i, name) in MON_NAMES.iter().enumerate() {
                    let mut k = 0;
                    while k < name.len() {
                        if tolower(*p.add(k) as i32) != tolower(name[k] as i32) {
                            break;
                        }
                        k += 1;
                    }
                    if k == name.len() {
                        (*tm).tm_mon = i as i32;
                        p = p.add(name.len());
                        matched = true;
                        break;
                    }
                }
                if !matched {
                    return core::ptr::null_mut();
                }
            }
            b'n' | b't' => {
                while *p == b' ' || *p == b'\t' {
                    p = p.add(1);
                }
            }
            b'%' => {
                if *p != b'%' {
                    return core::ptr::null_mut();
                }
                p = p.add(1);
            }
            _ => return core::ptr::null_mut(),
        }
        f = f.add(1);
    }
    p as *mut u8
}
