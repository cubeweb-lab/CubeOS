// кооперативные корутины со своим стеком
// переключение контекста сделано на x86_64 asm, как в setjmp.S
// Редактировал: CubeDev

use crate::stdlib::{free, malloc};
use core::sync::atomic::{AtomicPtr, Ordering};

pub const CORO_STACK_SIZE: usize = 64 * 1024;

pub const CORO_NEW: u32 = 0;
pub const CORO_RUNNING: u32 = 1;
pub const CORO_SUSPENDED: u32 = 2;
pub const CORO_FINISHED: u32 = 3;

pub type CoroEntry = extern "C" fn(*mut u8);

#[repr(C)]
pub struct Coro {
    rsp: usize,
    stack: *mut u8,
    stack_size: usize,
    state: u32,
    _pad: u32,
    caller: *mut Coro,
    // в это слово на стеке кладём адрес самой корутины, чтобы trampoline знал, кого завершать
    self_slot: *mut usize,
    entry: usize,
}

static mut MAIN_CORO: Coro = Coro {
    rsp: 0,
    stack: core::ptr::null_mut(),
    stack_size: 0,
    state: CORO_RUNNING,
    _pad: 0,
    caller: core::ptr::null_mut(),
    self_slot: core::ptr::null_mut(),
    entry: 0,
};

static CURRENT_CORO: AtomicPtr<Coro> = AtomicPtr::new(core::ptr::null_mut());

extern "C" {
    fn __qlibc_coro_switch(save: *mut usize, load: usize);
    fn __qlibc_coro_trampoline();
}

core::arch::global_asm!(
    r#"
    .global __qlibc_coro_switch
    .type __qlibc_coro_switch, @function
__qlibc_coro_switch:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    pushfq
    mov [rdi], rsp
    mov rsp, rsi
    popfq
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret

    .global __qlibc_coro_trampoline
    .type __qlibc_coro_trampoline, @function
__qlibc_coro_trampoline:
    mov rax, [rsp]
    mov rdi, [rsp + 8]
    mov r12, [rsp + 16]
    add rsp, 24
    and rsp, -16
    call rax
    mov rdi, r12
    call __qlibc_coro_finish
    ud2
    "#
);

fn current_slot() -> *mut Coro {
    let cur = CURRENT_CORO.load(Ordering::Relaxed);
    if cur.is_null() {
        unsafe { &raw mut MAIN_CORO }
    } else {
        cur
    }
}

#[no_mangle]
pub unsafe extern "C" fn __qlibc_coro_finish(co: *mut Coro) -> ! {
    let co = &mut *co;
    co.state = CORO_FINISHED;
    let caller = co.caller;
    CURRENT_CORO.store(caller, Ordering::Relaxed);
    __qlibc_coro_switch(&mut co.rsp, (*caller).rsp);
    core::hint::unreachable_unchecked()
}

impl Coro {
    /// создаёт корутину, но не запускает её
    pub fn new(entry: CoroEntry, arg: *mut u8, stack_size: usize) -> Option<Self> {
        let size = if stack_size == 0 { CORO_STACK_SIZE } else { stack_size };
        if size < 1024 {
            return None;
        }
        let size = size & !15;
        let stack = unsafe { malloc(size) };
        if stack.is_null() {
            return None;
        }
        let top = ((stack as usize) + size) & !15;
        // на стеке лежит начальный кадр для __qlibc_coro_switch
        let sp = top - 96;
        unsafe {
            let words = sp as *mut usize;
            *words.add(0) = 0x202;
            for i in 1..7 {
                *words.add(i) = 0;
            }
            *words.add(7) = __qlibc_coro_trampoline as *const () as usize;
            *words.add(8) = entry as *const () as usize;
            *words.add(9) = arg as usize;
            *words.add(10) = 0;
            *words.add(11) = 0;
        }
        Some(Self {
            rsp: sp,
            stack,
            stack_size: size,
            state: CORO_NEW,
            _pad: 0,
            caller: core::ptr::null_mut(),
            self_slot: (sp + 80) as *mut usize,
            entry: entry as *const () as usize,
        })
    }

    pub fn status(&self) -> u32 {
        self.state
    }

    pub fn is_finished(&self) -> bool {
        self.state == CORO_FINISHED
    }

    /// передаёт управление корутине; 0: она сделала yield, 1: завершилась, -1: ошибка
    pub unsafe fn resume(&mut self) -> i32 {
        let target = self as *mut Coro;
        if self.state == CORO_FINISHED {
            return 1;
        }
        if self.state == CORO_RUNNING {
            return -1;
        }
        let prev = current_slot();
        if core::ptr::eq(prev, target) {
            return -1;
        }
        *self.self_slot = target as usize;
        self.entry = target as usize;
        self.caller = prev;
        self.state = CORO_RUNNING;
        CURRENT_CORO.store(target, Ordering::Relaxed);
        __qlibc_coro_switch(&mut (*prev).rsp, self.rsp);
        if self.state == CORO_FINISHED { 1 } else { 0 }
    }
}

impl Drop for Coro {
    fn drop(&mut self) {
        if !self.stack.is_null() {
            unsafe { free(self.stack) };
            self.stack = core::ptr::null_mut();
        }
    }
}

/// отдаёт управление вызвавшей корутине
pub fn yield_now() {
    unsafe {
        let cur = CURRENT_CORO.load(Ordering::Relaxed);
        if cur.is_null() {
            return;
        }
        if core::ptr::eq(cur, &raw const MAIN_CORO as *mut Coro) {
            return;
        }
        let cur_ref = &mut *cur;
        let caller = cur_ref.caller;
        if caller.is_null() {
            return;
        }
        cur_ref.state = CORO_SUSPENDED;
        CURRENT_CORO.store(caller, Ordering::Relaxed);
        __qlibc_coro_switch(&mut cur_ref.rsp, (*caller).rsp);
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn coro_create(
    entry: Option<CoroEntry>,
    arg: *mut u8,
    stack_size: usize,
) -> *mut Coro {
    let entry = match entry {
        Some(f) => f,
        None => return core::ptr::null_mut(),
    };
    let co = malloc(core::mem::size_of::<Coro>()) as *mut Coro;
    if co.is_null() {
        return core::ptr::null_mut();
    }
    match Coro::new(entry, arg, stack_size) {
        Some(value) => {
            core::ptr::write(co, value);
            co
        }
        None => {
            free(co as *mut u8);
            core::ptr::null_mut()
        }
    }
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn coro_resume(co: *mut Coro) -> i32 {
    if co.is_null() {
        return -1;
    }
    (*co).resume()
}

#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn coro_yield() {
    yield_now();
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn coro_destroy(co: *mut Coro) {
    if co.is_null() {
        return;
    }
    core::ptr::drop_in_place(co);
    free(co as *mut u8);
}

#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn coro_status(co: *const Coro) -> u32 {
    if co.is_null() {
        return CORO_FINISHED;
    }
    (*co).state
}
