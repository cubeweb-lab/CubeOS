// Планировщик (sched.h). CubeOS использует собственный кооперативный планировщик.
// Редактировал: CubeDev

use crate::errno::{set_errno, EINVAL, ENOSYS};

#[repr(C)]
pub struct SchedParam {
    pub sched_priority: i32,
}

/// Уступает процессор другим задачам
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn sched_yield() -> i32 {
    core::hint::spin_loop();
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn sched_get_priority_max(policy: i32) -> i32 {
    match policy {
        0 => 0,
        1 => 99,
        2 => 99,
        _ => {
            set_errno(EINVAL);
            -1
        }
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn sched_get_priority_min(policy: i32) -> i32 {
    match policy {
        0 => 0,
        1 => 1,
        2 => 1,
        _ => {
            set_errno(EINVAL);
            -1
        }
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sched_getparam(_pid: i32, param: *mut SchedParam) -> i32 {
    if param.is_null() {
        set_errno(EINVAL);
        return -1;
    }
    (*param).sched_priority = 0;
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sched_setparam(_pid: i32, _param: *const SchedParam) -> i32 {
    set_errno(ENOSYS);
    -1
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn sched_getscheduler(_pid: i32) -> i32 {
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sched_setscheduler(
    _pid: i32,
    _policy: i32,
    _param: *const SchedParam,
) -> i32 {
    set_errno(ENOSYS);
    -1
}
