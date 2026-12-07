// src/cube_core/sched/mod.rs
pub mod task;
pub mod runqueue;
pub mod timeshare;
pub mod context;

pub use task::{Task, State, Qos};
use runqueue::{RunQueue, MAX_TASKS};
use timeshare::TimeshareState;
use core::sync::atomic::{AtomicUsize, Ordering};
use core::arch::asm;

static mut RQ: RunQueue = RunQueue::new();
static mut TS: TimeshareState = TimeshareState::new();
static CURRENT: AtomicUsize = AtomicUsize::new(0);
static NEXT_PID: AtomicUsize = AtomicUsize::new(1);
static mut KERNEL_CR3: u64 = 0;

pub fn init() {
    unsafe {
        KERNEL_CR3 = read_cr3();
        let idle = Task {
            rsp: 0, state: State::Running, pid: 0, qos: Qos::Idle,
            base_priority: 0, priority: 0, quantum: 1,
            ticks_waited: 0, stack_base: 0, stack_pages: 0,
            cr3: KERNEL_CR3, user_rsp: 0, user_rip: 0,
            ppid: 0, exit_code: 0,
            sig_pending: 0, sig_mask: 0, sig_handlers: [0; 32],
            name: *b"idle\0\0\0\0\0\0\0\0\0\0\0\0",
        };
        RQ.tasks[0] = idle;
        RQ.count = 1;
        CURRENT.store(0, Ordering::Relaxed);
    }
}

/// Создать kernel task (всегда CR3 = 0, identity).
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

        sp -= 8; *(sp as *mut u64) = 0;
        sp -= 8; *(sp as *mut u64) = entry as u64;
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
        t.stack_base = stack_base;
        t.stack_pages = stack_pages;
        t.cr3 = KERNEL_CR3;   // kernel task — identity
        let n = name.len().min(15);
        t.name[..n].copy_from_slice(&name[..n]);
        t.name[n] = 0;

        let idx = RQ.insert(t)?;
        Some(RQ.tasks[idx].pid)
    }
}

/// Создать user task с отдельным PML4.
/// Вызывается из `fork`/`exec` — PML4 уже создан VMM'ом.
pub fn spawn_user(
    pml4_phys: u64,
    user_rip: u64,
    user_rsp: u64,
    kernel_stack_base: u64,
    qos: Qos,
    name: &[u8],
) -> Option<u64> {
    unsafe {
        // Kernel-стек для задачи (на нём будет iretq в user)
        let stack_top = kernel_stack_base + 4096;
        let mut sp = stack_top;

        sp -= 8; *(sp as *mut u64) = 0;                // ABI padding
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
        t.stack_pages = 1;
        t.cr3 = pml4_phys;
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

/// Трамплин для user-task: iretq в user по user_rip/user_rsp.
/// Вызывается как entry kernel-task — на kernel-стеке.
#[no_mangle]
pub extern "C" fn user_entry_trampoline() -> ! {
    unsafe {
        // Текущий Task — взять user_rip/user_rsp
        let cur = CURRENT.load(Ordering::Relaxed);
        let rip = RQ.tasks[cur].user_rip;
        let rsp = RQ.tasks[cur].user_rsp;

        asm!(
            "mov ds, {s:x}",
             "mov es, {s:x}",
             "mov fs, {s:x}",
             "mov gs, {s:x}",
             "push 0x23",       // user SS
             "push {rsp}",
             "push 0x202",      // user RFLAGS
             "push 0x1B",       // user CS
             "push {rip}",
             "iretq",
             s = in(reg) 0x23u16,
             rsp = in(reg) rsp,
             rip = in(reg) rip,
             options(noreturn)
        );
    }
}

pub fn tick() {
    unsafe {
        TS.tick(&mut RQ);

        let cur = CURRENT.load(Ordering::Relaxed);

        if RQ.tasks[cur].quantum != u32::MAX {
            RQ.tasks[cur].quantum = RQ.tasks[cur].quantum.saturating_sub(1);
        }

        if RQ.tasks[cur].quantum > 0 { return; }

        let next = if let Some(n) = RQ.highest_ready() { n }
        else if let Some(n) = RQ.idle_task() { n }
        else { return; };

        if next == cur { return; }

        if RQ.tasks[cur].state == State::Running {
            RQ.tasks[cur].state = State::Ready;
            RQ.tasks[cur].reset_quantum();
            RQ.set_ready_bit(RQ.tasks[cur].priority);
        }
        RQ.tasks[next].state = State::Running;
        CURRENT.store(next, Ordering::Relaxed);

        context::context_switch(
            &mut RQ.tasks[cur].rsp,
            RQ.tasks[next].rsp,
            RQ.tasks[next].cr3,    // ← переключение PML4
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
        RQ.tasks[cur].exit_code = code;
        RQ.tasks[cur].state = State::Zombie;
        RQ.tasks[cur].quantum = 0;
    }
    loop {
        tick();
        unsafe { asm!("hlt") }
    }
}

pub fn task_state(pid: u64) -> State {
    unsafe {
        for i in 0..MAX_TASKS {
            if RQ.tasks[i].pid == pid { return RQ.tasks[i].state; }
        }
    }
    State::Zombie
}

pub fn current_pid() -> u64 {
    unsafe { RQ.tasks[CURRENT.load(Ordering::Relaxed)].pid }
}

pub fn current_cr3() -> u64 {
    unsafe { RQ.tasks[CURRENT.load(Ordering::Relaxed)].cr3 }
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
                    *t = Task::free();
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
