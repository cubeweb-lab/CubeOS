use crate::fs::FSManager;
use crate::vmm::{AddressSpace, USER_LIMIT};
use crate::sched::{self, Qos};

// Буфер загрузки ELF расширен до 2 МБ для поддержки крупных C-программ и BusyBox
// Редактировал: CubeDev
pub const MAX_PROGRAM_SIZE: usize = 2 * 1024 * 1024;

#[repr(C, align(4096))]
pub struct ProgramBuf(pub [u8; MAX_PROGRAM_SIZE]);

#[link_section = ".program_buf"]
pub static mut PROGRAM_BUF: ProgramBuf = ProgramBuf([0; MAX_PROGRAM_SIZE]);
const KERNEL_STACK_PAGES: usize = 16;
const USER_STACK_TOP: u64 = USER_LIMIT - 0x10000;   // 0x7FFF_FFFF_0000
const USER_STACK_PAGES: u64 = 16;

pub fn exec_user(
    fs: &FSManager,
    path: &str,
    qos: Qos,
) -> Option<u64> {
    unsafe {
        let size = fs.read_file(path, &mut PROGRAM_BUF.0)?;
        if size < 4 || PROGRAM_BUF.0[0..4] != *b"\x7fELF" {
            crate::serial::send_string("[LOADER] Invalid ELF magic\n");
            return None;
        }

        let mut aspace = AddressSpace::new()?;
        crate::serial::send_string("[LOADER] AddressSpace created\n");

        match spawn_program_args(&mut aspace, &PROGRAM_BUF.0[..size], path, qos, &[path.as_bytes()], None) {
            Some(pid) => Some(pid),
            None => {
                crate::vmm::destroy_pml4(aspace.pml4_phys());
                None
            }
        }
    }
}

// Ownership of `aspace` passes to the task only on success; the caller frees it otherwise.
pub(crate) fn spawn_program(aspace: &mut AddressSpace, image: &[u8], path: &str, qos: Qos) -> Option<u64> {
    spawn_program_args(aspace, image, path, qos, &[path.as_bytes()], None)
}

fn setup_argv(aspace: &mut AddressSpace, args: &[&[u8]], aux: &[(u64, u64)]) -> Option<u64> {
    let count = args.len().min(32);
    if count == 0 {
        return None;
    }
    let mut total = 0usize;
    for arg in args.iter().take(count) {
        total = total.checked_add(arg.len() + 1)?;
    }
    let top = USER_STACK_TOP as usize;
    let words = count + aux.len() * 2 + 5;
    if total + words * 8 + 64 >= (USER_STACK_PAGES as usize) * 4096 {
        return None;
    }
    let str_start = (top - total) & !7usize;
    let mut cursor = str_start;
    let mut ptrs = [0usize; 32];
    for (i, arg) in args.iter().take(count).enumerate() {
        ptrs[i] = cursor;
        if !aspace.write_user_bytes(cursor as u64, arg) {
            return None;
        }
        cursor += arg.len();
        if !aspace.write_user_bytes(cursor as u64, &[0]) {
            return None;
        }
        cursor += 1;
    }
    let rsp = (str_start - words * 8) & !15usize;
    if !aspace.write_user_bytes(rsp as u64, &(count as u64).to_le_bytes()) {
        return None;
    }
    for i in 0..count {
        if !aspace.write_user_bytes((rsp + 8 + i * 8) as u64, &(ptrs[i] as u64).to_le_bytes()) {
            return None;
        }
    }
    // завершающий ноль для argv и пустой envp
    if !aspace.write_user_bytes((rsp + 8 + count * 8) as u64, &0u64.to_le_bytes()) {
        return None;
    }
    if !aspace.write_user_bytes((rsp + 8 + (count + 1) * 8) as u64, &0u64.to_le_bytes()) {
        return None;
    }
    let mut off = rsp + 8 + (count + 2) * 8;
    for &(kind, value) in aux {
        if !aspace.write_user_bytes(off as u64, &kind.to_le_bytes()) {
            return None;
        }
        if !aspace.write_user_bytes((off + 8) as u64, &value.to_le_bytes()) {
            return None;
        }
        off += 16;
    }
    // AT_NULL закрывает auxv, иначе libc читает стек до неотображённой страницы
    if !aspace.write_user_bytes(off as u64, &0u64.to_le_bytes()) {
        return None;
    }
    if !aspace.write_user_bytes((off + 8) as u64, &0u64.to_le_bytes()) {
        return None;
    }
    Some(rsp as u64)
}

pub(crate) fn spawn_program_args(
    aspace: &mut AddressSpace,
    image: &[u8],
    path: &str,
    qos: Qos,
    args: &[&[u8]],
    inherit_from: Option<usize>,
) -> Option<u64> {
    let program = crate::elf::load_elf(image, aspace)?;
    crate::serial::send_string("[LOADER] ELF mapped at 0x");
    let mut hb = [0u8; 16];
    for i in 0..16 {
        let n = ((program.entry_point >> ((15 - i) * 4)) & 0xF) as u8;
        hb[i] = if n < 10 { b'0' + n } else { b'A' + n - 10 };
    }
    crate::serial::send_string(core::str::from_utf8(&hb).unwrap_or("?"));
    crate::serial::send_string("\n");

    for i in 0..USER_STACK_PAGES {
        let v = USER_STACK_TOP - (i + 1) * 4096;
        if aspace.map_user_zeroed(v, true).is_none() {
            crate::serial::send_string("[LOADER] Failed to map user stack\n");
            return None;
        }
    }
    crate::serial::send_string("[LOADER] User stack mapped\n");

    let default_args = [path.as_bytes()];
    let argv = if args.is_empty() { &default_args[..] } else { args };
    // Linux ABI: auxv нужен glibc и busybox, иначе старт читает мусор
    let aux = [
        (6u64, 4096u64),
        (3, program.base_addr + program.phoff),
        (4, program.phentsize as u64),
        (5, program.phnum as u64),
        (7, 0),
        (8, 0),
        (9, program.entry_point),
        (11, 0),
        (12, 0),
        (13, 0),
        (14, 0),
        (23, 0),
    ];
    let user_rsp = match setup_argv(aspace, argv, &aux) {
        Some(rsp) => rsp,
        None => {
            crate::serial::send_string("[LOADER] Failed to build argv\n");
            return None;
        }
    };

    let mut frames = [None; KERNEL_STACK_PAGES];
    let mut base = 0u64;
    for (index, slot) in frames.iter_mut().enumerate() {
        let frame = match crate::memory::allocate_frame() {
            Some(frame) => frame,
            None => {
                for taken in frames.iter().flatten() {
                    crate::memory::deallocate_frame(*taken);
                }
                return None;
            }
        };
        let addr = frame.start_address().as_u64();
        if index == 0 {
            base = addr;
        } else if addr != base + (index as u64) * 4096 {
            crate::memory::deallocate_frame(frame);
            for taken in frames.iter().flatten() {
                crate::memory::deallocate_frame(*taken);
            }
            return None;
        }
        *slot = Some(frame);
    }
    let kernel_stack_base = crate::memory::phys_to_virt(base);

    let name = path.rsplit('/').next().unwrap_or("user");
    let pid = sched::spawn_user(
        aspace.pml4_phys(),
        program.entry_point,
        user_rsp,
        kernel_stack_base,
        KERNEL_STACK_PAGES,
        qos,
        name.as_bytes(),
    );
    if pid.is_none() {
        for frame in frames.iter().flatten() {
            crate::memory::deallocate_frame(*frame);
        }
    } else if let Some(pid) = pid {
        crate::syscall::init_task_fds_for_pid(pid, inherit_from);
    }
    pid
}
