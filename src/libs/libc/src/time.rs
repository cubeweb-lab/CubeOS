// Функции работы со временем и часами (time.h).
// Редактировал: CubeDev

use crate::errno::{check_syscall, set_errno, EFAULT};

pub use cube_syscall::{TimeSpec, CLOCK_MONOTONIC, CLOCK_REALTIME};


/// Получает текущее время от указанных часов `clk_id`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn clock_gettime(clk_id: i32, tp: *mut TimeSpec) -> i32 {
    if tp.is_null() {
        set_errno(EFAULT);
        return -1;
    }

    check_syscall(cube_syscall::clock_gettime(clk_id as usize, &mut *tp)) as i32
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
