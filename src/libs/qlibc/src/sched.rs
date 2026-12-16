// Планировщик (sched.h). CubeOS использует собственный кооперативный планировщик.
// Редактировал: CubeDev

use crate::errno::{set_errno, EFAULT, EINVAL};

#[repr(C)]
pub struct SchedParam {
    pub sched_priority: i32,
}

// Текущая политика и приоритет планирования (хранятся в libc).
static mut CURRENT_POLICY: i32 = 0;
static mut CURRENT_PRIORITY: i32 = 0;

fn policy_valid(policy: i32) -> bool {
    matches!(policy, 0 | 1 | 2)
}

fn priority_valid(policy: i32, priority: i32) -> bool {
    match policy {
        0 => priority == 0,
        1 | 2 => (1..=99).contains(&priority),
        _ => false,
    }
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
pub unsafe extern "C" fn sched_getparam(pid: i32, param: *mut SchedParam) -> i32 {
    if pid < 0 {
        set_errno(EINVAL);
        return -1;
    }
    if param.is_null() {
        set_errno(EFAULT);
        return -1;
    }
    (*param).sched_priority = CURRENT_PRIORITY;
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sched_setparam(pid: i32, param: *const SchedParam) -> i32 {
    if pid < 0 {
        set_errno(EINVAL);
        return -1;
    }
    if param.is_null() {
        set_errno(EFAULT);
        return -1;
    }
    let policy = CURRENT_POLICY;
    let priority = (*param).sched_priority;
    if !priority_valid(policy, priority) {
        set_errno(EINVAL);
        return -1;
    }
    CURRENT_PRIORITY = priority;
    0
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sched_getscheduler(pid: i32) -> i32 {
    if pid < 0 {
        set_errno(EINVAL);
        return -1;
    }
    CURRENT_POLICY
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sched_setscheduler(
    pid: i32,
    policy: i32,
    param: *const SchedParam,
) -> i32 {
    if pid < 0 {
        set_errno(EINVAL);
        return -1;
    }
    if !policy_valid(policy) {
        set_errno(EINVAL);
        return -1;
    }
    if param.is_null() {
        set_errno(EFAULT);
        return -1;
    }
    let priority = (*param).sched_priority;
    if !priority_valid(policy, priority) {
        set_errno(EINVAL);
        return -1;
    }
    CURRENT_POLICY = policy;
    CURRENT_PRIORITY = priority;
    0
}
