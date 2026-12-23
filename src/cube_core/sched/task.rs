// src/cube_core/sched/task.rs

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum State { Free, Ready, Running, Zombie, Blocked }

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum Qos {
    Interactive,
    Initiated,
    Utility,
    Background,
    Idle,
}

impl Qos {
    pub fn base_priority(self) -> u8 {
        match self {
            Qos::Interactive => 120,
            Qos::Initiated   => 100,
            Qos::Utility     => 60,
            Qos::Background  => 20,
            Qos::Idle        => 0,
        }
    }

    pub fn quantum_ticks(self) -> u32 {
        match self {
            Qos::Interactive => 1,
            Qos::Initiated   => 2,
            Qos::Utility     => 3,
            Qos::Background  => 5,
            Qos::Idle        => 1,
        }
    }
}

#[derive(Copy, Clone)]
pub struct UserRegs {
    pub rbx: u64,
    pub rbp: u64,
    pub r12: u64,
    pub r13: u64,
    pub r14: u64,
    pub r15: u64,
}

impl UserRegs {
    pub const fn zero() -> Self {
        Self { rbx: 0, rbp: 0, r12: 0, r13: 0, r14: 0, r15: 0 }
    }
}

#[repr(C)]
pub struct Task {
    pub rsp: u64,
    pub state: State,
    pub pid: u64,
    pub qos: Qos,
    pub base_priority: u8,
    pub priority: u8,
    pub quantum: u32,
    pub ticks_waited: u32,
    pub stack_base: u64,
    pub stack_pages: usize,

    /// PML4 для этого процесса. 0 = kernel task (identity, KERNEL_CR3).
    /// Владелец AddressSpace: при reap зомби-задачи освобождается через vmm::destroy_pml4(cr3).
    pub cr3: u64,
    pub user_rsp: u64,
    pub user_rip: u64,
    /// Идентификатор родительского процесса (PPID) и код завершения
    /// Редактировал: CubeDev
    pub ppid: u64,
    pub exit_code: i32,
    /// Битовая маска ожидающих и заблокированных сигналов POSIX (1..31)
    /// Редактировал: CubeDev
    pub sig_pending: u64,
    pub sig_mask: u64,
    pub sig_handlers: [u64; 32],
    pub name: [u8; 16],
    /// база TLS (IA32_FS_BASE) для linux-совместимых программ
    pub fs_base: u64,
    /// загружен ли образ с linux ABI (glibc/busybox)
    pub linux_abi: bool,
    /// callee-saved регистры для старта дочернего процесса после fork/clone
    pub regs: UserRegs,
}

impl Task {
    pub const fn free() -> Self {
        Self {
            rsp: 0, state: State::Free, pid: 0, qos: Qos::Idle,
            base_priority: 0, priority: 0, quantum: 0, ticks_waited: 0,
            stack_base: 0, stack_pages: 0,
            cr3: 0, user_rsp: 0, user_rip: 0,
            ppid: 0, exit_code: 0,
            sig_pending: 0, sig_mask: 0, sig_handlers: [0; 32],
            name: [0; 16],
            fs_base: 0, linux_abi: false, regs: UserRegs::zero(),
        }
    }

    pub fn reset_quantum(&mut self) {
        self.quantum = self.qos.quantum_ticks();
    }

    pub fn is_user(&self) -> bool {
        // у задач ядра нет пользовательской точки входа, по ней их и отличаем
        self.cr3 != 0 && self.user_rip != 0
    }
}

