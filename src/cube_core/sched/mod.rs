pub mod task;
pub mod runqueue;
pub mod timeshare;
pub mod context;

pub use task::{Task, State, Qos, UserRegs};
use runqueue::{RunQueue, MAX_TASKS};
use timeshare::TimeshareState;
use core::sync::atomic::{AtomicUsize, Ordering};
use core::arch::asm;

static mut RQ: RunQueue = RunQueue::new();
static mut TS: TimeshareState = TimeshareState::new();
static CURRENT: AtomicUsize = AtomicUsize::new(0);
static NEXT_PID: AtomicUsize = AtomicUsize::new(1);
static mut KERNEL_CR3: u64 = 0;

// Для naked trampoline — глобалы
#[no_mangle]
pub static mut USER_RSP_GLOBAL: u64 = 0;
#[no_mangle]
pub static mut USER_RIP_GLOBAL: u64 = 0;
#[no_mangle]
pub static mut ENTRY_RBX: u64 = 0;
#[no_mangle]
pub static mut ENTRY_RBP: u64 = 0;
#[no_mangle]
pub static mut ENTRY_R12: u64 = 0;
#[no_mangle]
pub static mut ENTRY_R13: u64 = 0;
#[no_mangle]
pub static mut ENTRY_R14: u64 = 0;
#[no_mangle]
pub static mut ENTRY_R15: u64 = 0;

pub fn init() {
    unsafe {
        let cr3: u64;
        asm!("mov {}, cr3", out(reg) cr3);
        KERNEL_CR3 = cr3;

        let idle = Task {
            rsp: 0, state: State::Running, pid: 0, qos: Qos::Idle,
            base_priority: 0, priority: 0, quantum: 1,
            ticks_waited: 0, stack_base: 0, stack_pages: 0,
            cr3: KERNEL_CR3, user_rsp: 0, user_rip: 0,
            ppid: 0, exit_code: 0,
            sig_pending: 0, sig_mask: 0, sig_handlers: [0; 32],
            name: *b"idle\0\0\0\0\0\0\0\0\0\0\0\0",
            fs_base: 0, linux_abi: false, regs: UserRegs::zero(),
        };
        RQ.tasks[0] = idle;
        RQ.count = 1;
        CURRENT.store(0, Ordering::Relaxed);
    }
    crate::tss::init();
}

pub fn kernel_cr3() -> u64 { unsafe { KERNEL_CR3 } }

pub fn spawn(
    entry: extern "C" fn() -> !,
             stack_base: u64,
             stack_pages: usize,
             qos: Qos,
             name: &[u8],
) -> Option<u64> {
    unsafe {
        let stack_top = stack_base + (stack_pages as u64) * 4096;
        let mut sp = stack_top;

        sp -= 8; *(sp as *mut u64) = 0;          // ABI padding
        sp -= 8; *(sp as *mut u64) = entry as u64;
        for _ in 0..6 { sp -= 8; *(sp as *mut u64) = 0; }
        sp -= 8; *(sp as *mut u64) = 0x202;      // RFLAGS (последним = внизу)

        let mut t = Task::free();
        t.rsp = sp;
        t.state = State::Ready;
        t.pid = NEXT_PID.fetch_add(1, Ordering::Relaxed) as u64;
        t.qos = qos;
        t.base_priority = qos.base_priority();
        t.priority = qos.base_priority();
        t.quantum = qos.quantum_ticks();
        t.stack_base = stack_base;
        t.stack_pages = stack_pages;
        t.cr3 = KERNEL_CR3;
        let n = name.len().min(15);
        t.name[..n].copy_from_slice(&name[..n]);
        t.name[n] = 0;

        let idx = RQ.insert(t)?;
        Some(RQ.tasks[idx].pid)
    }
}

pub fn spawn_user(
    cr3: u64,
    user_rip: u64,
    user_rsp: u64,
    kernel_stack_base: u64,
    stack_pages: usize,
    qos: Qos,
    name: &[u8],
) -> Option<u64> {
    unsafe {
        let stack_top = kernel_stack_base + (stack_pages as u64) * 4096;
        let mut sp = stack_top;

        sp -= 8; *(sp as *mut u64) = 0;
        sp -= 8; *(sp as *mut u64) = user_entry_trampoline as u64;
        for _ in 0..6 { sp -= 8; *(sp as *mut u64) = 0; }
        sp -= 8; *(sp as *mut u64) = 0x202;

        let mut t = Task::free();
        t.rsp = sp;
        t.state = State::Ready;
        t.pid = NEXT_PID.fetch_add(1, Ordering::Relaxed) as u64;
        t.qos = qos;
        t.base_priority = qos.base_priority();
        t.priority = qos.base_priority();
        t.quantum = qos.quantum_ticks();
        t.stack_base = kernel_stack_base;
        t.stack_pages = stack_pages;
        t.cr3 = cr3;
        t.user_rsp = user_rsp;
        t.user_rip = user_rip;
        t.ppid = RQ.tasks[CURRENT.load(Ordering::Relaxed)].pid;
        let n = name.len().min(15);
        t.name[..n].copy_from_slice(&name[..n]);
        t.name[n] = 0;

        let idx = RQ.insert(t)?;
        Some(RQ.tasks[idx].pid)
    }
}

/// Naked trampoline: переключает в Ring 3 через iretq.
#[unsafe(naked)]
pub(crate) extern "C" fn user_entry_trampoline() -> ! {
    core::arch::naked_asm!(
        "mov rax, [rip + {user_rsp}]",

        "push 0x23",
        "push rax",
        "push 0x202",
        "push 0x1B",
        "push qword ptr [rip + {user_rip}]",
        "mov rbx, [rip + {reg_rbx}]",
        "mov rbp, [rip + {reg_rbp}]",
        "mov r12, [rip + {reg_r12}]",
        "mov r13, [rip + {reg_r13}]",
        "mov r14, [rip + {reg_r14}]",
        "mov r15, [rip + {reg_r15}]",
        "xor eax, eax",
        // в Linux ABI rdx на входе это rtld_fini, для статики там ноль
        "xor edx, edx",
        "iretq",

        user_rsp = sym USER_RSP_GLOBAL,
        user_rip = sym USER_RIP_GLOBAL,
        reg_rbx = sym ENTRY_RBX,
        reg_rbp = sym ENTRY_RBP,
        reg_r12 = sym ENTRY_R12,
        reg_r13 = sym ENTRY_R13,
        reg_r14 = sym ENTRY_R14,
        reg_r15 = sym ENTRY_R15,
    );
}

unsafe fn free_task_slot(i: usize) {
    let t = &mut RQ.tasks[i];
    if t.is_user() && t.cr3 != KERNEL_CR3 {
        crate::vmm::destroy_pml4(t.cr3);
    }
    for p in 0..t.stack_pages {
        let virt = t.stack_base + (p as u64) * 4096;
        crate::memory::deallocate_frame(crate::memory::virt_to_frame(virt));
    }
    *t = Task::free();
    RQ.count = RQ.count.saturating_sub(1);
}

// вызывается из тика другой задачи: зомби может ещё выполняться в exit_current
// зомби с живым родителем ждут, пока его не заберёт waitpid
fn reap_zombies(cur: usize) {
    unsafe {
        for i in 0..MAX_TASKS {
            if i == cur || RQ.tasks[i].state != State::Zombie { continue; }
            let ppid = RQ.tasks[i].ppid;
            let mut parent_alive = false;
            if ppid != 0 {
                for j in 0..MAX_TASKS {
                    if j != i && RQ.tasks[j].state != State::Free && RQ.tasks[j].pid == ppid {
                        parent_alive = true;
                        break;
                    }
                }
            }
            if parent_alive { continue; }
            free_task_slot(i);
            crate::serial::send_string("[SCHED] zombie task reaped\n");
        }
    }
}

pub fn tick() {
    unsafe {
        TS.tick(&mut RQ);
        let cur = CURRENT.load(Ordering::Relaxed);
        reap_zombies(cur);

        if RQ.tasks[cur].quantum != u32::MAX {
            RQ.tasks[cur].quantum = RQ.tasks[cur].quantum.saturating_sub(1);
        }
        if RQ.tasks[cur].quantum > 0 { return; }

        let next = match RQ.next_ready(cur) {
            Some(n) => n,
            None => {
                // конкурентов нет, текущая задача продолжает работу
                if RQ.tasks[cur].state == State::Running {
                    RQ.tasks[cur].reset_quantum();
                    return;
                }
                match RQ.idle_task() {
                    Some(n) => n,
                    None => return,
                }
            }
        };
        if next == cur {
            RQ.tasks[cur].reset_quantum();
            return;
        }

        if RQ.tasks[cur].state == State::Running {
            RQ.tasks[cur].state = State::Ready;
            RQ.tasks[cur].reset_quantum();
            RQ.set_ready_bit(RQ.tasks[cur].priority);
        }
        RQ.tasks[next].state = State::Running;
        CURRENT.store(next, Ordering::Relaxed);

        if RQ.tasks[next].is_user() {
            let task = &RQ.tasks[next];
            let kernel_top = task.stack_base + (task.stack_pages as u64) * 4096;
            crate::tss::set_rsp0(kernel_top);
            crate::syscall::set_kernel_rsp(kernel_top);
            USER_RSP_GLOBAL = task.user_rsp;
            USER_RIP_GLOBAL = task.user_rip;
            ENTRY_RBX = task.regs.rbx;
            ENTRY_RBP = task.regs.rbp;
            ENTRY_R12 = task.regs.r12;
            ENTRY_R13 = task.regs.r13;
            ENTRY_R14 = task.regs.r14;
            ENTRY_R15 = task.regs.r15;
            set_fs_base(task.fs_base);
        }

        context::context_switch(
            &mut RQ.tasks[cur].rsp,
            RQ.tasks[next].rsp,
            RQ.tasks[next].cr3,
        );
    }
}

pub fn exit_current() -> ! {
    exit_current_with_code(0)
}


/// Завершает текущую задачу с сохранением кода возврата для waitpid
/// Редактировал: CubeDev
pub fn exit_current_with_code(code: i32) -> ! {
    unsafe {
        let cur = CURRENT.load(Ordering::Relaxed);
        crate::syscall::close_task_fds(cur);
        RQ.tasks[cur].exit_code = code;
        RQ.tasks[cur].state = State::Zombie;
        RQ.tasks[cur].quantum = 0;
    }
    loop { tick(); unsafe { asm!("hlt") } }
}

pub fn task_state(pid: u64) -> State {
    unsafe {
        for i in 0..MAX_TASKS {
            if RQ.tasks[i].pid == pid { return RQ.tasks[i].state; }
        }
    }
    State::Zombie
}

pub fn current_slot() -> usize {
    CURRENT.load(Ordering::Relaxed)
}

pub fn pid_to_slot(pid: u64) -> Option<usize> {
    unsafe {
        for i in 0..MAX_TASKS {
            if RQ.tasks[i].pid == pid && RQ.tasks[i].state != State::Free {
                return Some(i);
            }
        }
    }
    None
}

pub fn current_pid() -> u64 {
    unsafe { RQ.tasks[CURRENT.load(Ordering::Relaxed)].pid }
}

pub fn current_cr3() -> u64 {
    unsafe { RQ.tasks[CURRENT.load(Ordering::Relaxed)].cr3 }
}

const IA32_FS_BASE: u32 = 0xC0000100;

unsafe fn set_fs_base(base: u64) {
    let lo = base as u32;
    let hi = (base >> 32) as u32;
    asm!("wrmsr", in("ecx") IA32_FS_BASE, in("eax") lo, in("edx") hi);
}

pub fn current_fs_base() -> u64 {
    unsafe { RQ.tasks[CURRENT.load(Ordering::Relaxed)].fs_base }
}

pub fn set_current_fs_base(base: u64) {
    unsafe {
        RQ.tasks[CURRENT.load(Ordering::Relaxed)].fs_base = base;
        set_fs_base(base);
    }
}

pub fn current_linux_abi() -> bool {
    unsafe { RQ.tasks[CURRENT.load(Ordering::Relaxed)].linux_abi }
}

pub fn set_task_linux_abi(pid: u64, value: bool) {
    if let Some(slot) = pid_to_slot(pid) {
        unsafe { RQ.tasks[slot].linux_abi = value; }
    }
}

pub fn set_current_linux_abi(value: bool) {
    unsafe { RQ.tasks[CURRENT.load(Ordering::Relaxed)].linux_abi = value; }
}

pub fn set_task_fs_base(pid: u64, base: u64) {
    if let Some(slot) = pid_to_slot(pid) {
        unsafe { RQ.tasks[slot].fs_base = base; }
    }
}

pub fn set_task_regs(pid: u64, regs: UserRegs) {
    if let Some(slot) = pid_to_slot(pid) {
        unsafe { RQ.tasks[slot].regs = regs; }
    }
}

pub fn inherit_user_state(pid: u64, parent_slot: usize) {
    if let Some(slot) = pid_to_slot(pid) {
        unsafe {
            RQ.tasks[slot].fs_base = RQ.tasks[parent_slot].fs_base;
            RQ.tasks[slot].linux_abi = RQ.tasks[parent_slot].linux_abi;
        }
    }
}

/// заменяет текущий пользовательский образ и переходит в ring 3 по новой точке входа
pub fn replace_current_user(cr3: u64, entry: u64, rsp: u64, fs_base: u64) -> ! {
    unsafe {
        let cur = CURRENT.load(Ordering::Relaxed);
        let old_cr3 = RQ.tasks[cur].cr3;
        RQ.tasks[cur].cr3 = cr3;
        RQ.tasks[cur].user_rip = entry;
        RQ.tasks[cur].user_rsp = rsp;
        RQ.tasks[cur].fs_base = fs_base;
        let kernel_top = RQ.tasks[cur].stack_base + (RQ.tasks[cur].stack_pages as u64) * 4096;
        crate::tss::set_rsp0(kernel_top);
        crate::syscall::set_kernel_rsp(kernel_top);
        RQ.tasks[cur].regs = UserRegs::zero();
        USER_RSP_GLOBAL = rsp;
        USER_RIP_GLOBAL = entry;
        ENTRY_RBX = 0;
        ENTRY_RBP = 0;
        ENTRY_R12 = 0;
        ENTRY_R13 = 0;
        ENTRY_R14 = 0;
        ENTRY_R15 = 0;
        asm!("mov cr3, {}", in(reg) cr3);
        set_fs_base(fs_base);
        if old_cr3 != KERNEL_CR3 && old_cr3 != 0 {
            crate::vmm::destroy_pml4(old_cr3);
        }
        user_entry_trampoline();
    }
}


/// Возвращает PPID текущего процесса
/// Редактировал: CubeDev
pub fn current_ppid() -> u64 {
    unsafe { RQ.tasks[CURRENT.load(Ordering::Relaxed)].ppid }
}


/// Ожидает завершения дочернего процесса (waitpid); возвращает PID или отрицательный код (-ECHILD = -10)
/// Редактировал: CubeDev
pub fn wait_pid(target_pid: i64, status_ptr: *mut i32, options: u64) -> i64 {
    let cur_pid = current_pid();
    let wnohang = (options & 1) != 0;

    loop {
        let mut has_child = false;
        unsafe {
            for i in 0..MAX_TASKS {
                let t = &mut RQ.tasks[i];
                if t.state == State::Free || t.ppid != cur_pid {
                    continue;
                }
                if target_pid > 0 && t.pid != target_pid as u64 {
                    continue;
                }
                has_child = true;
                if t.state == State::Zombie {
                    let child_pid = t.pid as i64;
                    if !status_ptr.is_null() {
                        *status_ptr = (t.exit_code & 0xFF) << 8;
                    }
                    free_task_slot(i);
                    return child_pid;
                }
            }
        }

        if !has_child {
            return -10; // ECHILD
        }

        if wnohang {
            return 0;
        }

        tick();
        unsafe { asm!("sti; hlt; cli"); }
    }
}


/// Отправляет сигнал процессу `target_pid` (kill)
/// Редактировал: CubeDev
pub fn send_signal(target_pid: u64, sig: u32) -> i64 {
    if sig >= 32 {
        return -22; // EINVAL
    }

    unsafe {
        for i in 0..MAX_TASKS {
            let t = &mut RQ.tasks[i];
            if t.state != State::Free && t.pid == target_pid {
                if sig == 0 {
                    return 0;
                }
                t.sig_pending |= 1u64 << sig;
                // SIGKILL (9) или SIGTERM (15) без пользовательского обработчика завершают задачу
                if sig == 9 || (sig == 15 && t.sig_handlers[sig as usize] == 0) {
                    t.exit_code = 128 + sig as i32;
                    t.state = State::Zombie;
                    t.quantum = 0;
                }
                return 0;
            }
        }
    }
    -3 // ESRCH
}


/// Устанавливает обработчик сигнала для текущего процесса (sigaction)
/// Редактировал: CubeDev
pub fn set_sigaction(sig: u32, handler: u64) -> i64 {
    if sig == 0 || sig >= 32 || sig == 9 || sig == 19 {
        return -22; // EINVAL
    }

    unsafe {
        let cur = CURRENT.load(Ordering::Relaxed);
        let old = RQ.tasks[cur].sig_handlers[sig as usize];
        RQ.tasks[cur].sig_handlers[sig as usize] = handler;
        old as i64
    }
}


/// Изменяет маску заблокированных сигналов текущего процесса (sigprocmask)
/// Редактировал: CubeDev
pub fn update_sigprocmask(how: u64, new_set: Option<u64>, old_set_ptr: *mut u64) -> i64 {
    unsafe {
        let cur = CURRENT.load(Ordering::Relaxed);
        if !old_set_ptr.is_null() {
            *old_set_ptr = RQ.tasks[cur].sig_mask;
        }
        if let Some(set_val) = new_set {
            // SIGKILL (9) и SIGSTOP (19) не могут быть заблокированы
            let sanitized = set_val & !((1u64 << 9) | (1u64 << 19));
            match how {
                0 => RQ.tasks[cur].sig_mask |= sanitized,  // SIG_BLOCK
                1 => RQ.tasks[cur].sig_mask &= !sanitized, // SIG_UNBLOCK
                2 => RQ.tasks[cur].sig_mask = sanitized,   // SIG_SETMASK
                _ => return -22, // EINVAL
            }
        }
    }
    0
}

pub fn set_qos(pid: u64, qos: Qos) {
    unsafe {
        for i in 0..MAX_TASKS {
            if RQ.tasks[i].pid == pid && RQ.tasks[i].state != State::Free {
                RQ.tasks[i].qos = qos;
                RQ.tasks[i].base_priority = qos.base_priority();
                RQ.tasks[i].priority = qos.base_priority();
                RQ.tasks[i].reset_quantum();
            }
        }
    }
}

fn read_cr3() -> u64 {
    let cr3: u64;
    unsafe { asm!("mov {}, cr3", out(reg) cr3); }
    cr3
}
