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
const USER_STACK_PAGES: u64 = 64;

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

const DEFAULT_ENV: [&[u8]; 6] = [
    b"PATH=/bin",
    b"HOME=/",
    b"PWD=/",
    b"USER=root",
    b"SHELL=/bin/csh",
    b"TERM=linux",
];

fn is_linux_abi(data: &[u8]) -> bool {
    if data.len() < 64 || &data[0..4] != b"\x7fELF" {
        return false;
    }
    let phoff = u64::from_le_bytes(data[32..40].try_into().unwrap_or([0; 8])) as usize;
    let phentsize = u16::from_le_bytes(data[54..56].try_into().unwrap_or([0; 2])) as usize;
    let phnum = u16::from_le_bytes(data[56..58].try_into().unwrap_or([0; 2])) as usize;
    if phentsize < 56 {
        return false;
    }
    for idx in 0..phnum {
        let off = match phoff.checked_add(idx * phentsize) {
            Some(v) if v + 56 <= data.len() => v,
            _ => break,
        };
        let p_type = u32::from_le_bytes(data[off..off + 4].try_into().unwrap_or([0; 4]));
        if p_type == 3 {
            return true;
        }
        if p_type == 4 {
            let p_offset = u64::from_le_bytes(data[off + 8..off + 16].try_into().unwrap_or([0; 8])) as usize;
            let p_filesz = u64::from_le_bytes(data[off + 32..off + 40].try_into().unwrap_or([0; 8])) as usize;
            if p_offset.checked_add(p_filesz).map(|e| e > data.len()).unwrap_or(true) {
                continue;
            }
            let mut pos = p_offset;
            let end = p_offset + p_filesz;
            while pos + 12 <= end {
                let namesz = u32::from_le_bytes(data[pos..pos + 4].try_into().unwrap_or([0; 4])) as usize;
                let descsz = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().unwrap_or([0; 4])) as usize;
                let ntype = u32::from_le_bytes(data[pos + 8..pos + 12].try_into().unwrap_or([0; 4]));
                let name_start = pos + 12;
                let desc_start = name_start + ((namesz + 3) & !3);
                let next = desc_start + ((descsz + 3) & !3);
                if next > end || desc_start > end {
                    break;
                }
                // .note.ABI-tag: GNU, тип NT_GNU_ABI_TAG (1), OS=Linux (0)
                // .note.gnu.property тоже имеет name GNU, но другой тип и размер
                if ntype == 1 && namesz == 4 && descsz == 16
                    && &data[name_start..name_start + 4] == b"GNU\0"
                    && desc_start + 16 <= end
                    && u32::from_le_bytes(data[desc_start..desc_start + 4].try_into().unwrap_or([1; 4])) == 0
                {
                    return true;
                }
                pos = next;
            }
        }
    }
    false
}

fn setup_argv(
    aspace: &mut AddressSpace,
    args: &[&[u8]],
    env: &[&[u8]],
    aux: &[(u64, u64)],
) -> Option<u64> {
    let count = args.len().min(32);
    if count == 0 {
        return None;
    }
    let ecount = env.len().min(32);
    let mut total = 0usize;
    for arg in args.iter().take(count) {
        total = total.checked_add(arg.len() + 1)?;
    }
    for item in env.iter().take(ecount) {
        total = total.checked_add(item.len() + 1)?;
    }
    let top = USER_STACK_TOP as usize;
    let aux_total = aux.len() + 1;
    let words = 1 + count + 1 + ecount + 1 + aux_total * 2 + 2;
    if total + 16 + words * 8 + 64 >= (USER_STACK_PAGES as usize) * 4096 {
        return None;
    }
    let rand_addr = (top - 16) & !7usize;
    let rand_bytes = [0x9eu8, 0x37, 0x79, 0xb9, 0x7f, 0x4a, 0x7c, 0x15, 0xf3, 0x9c, 0xc1, 0x1f, 0x2b, 0x8d, 0x44, 0xe6];
    if !aspace.write_user_bytes(rand_addr as u64, &rand_bytes) {
        return None;
    }
    let str_start = (rand_addr - total) & !7usize;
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
    let mut env_ptrs = [0usize; 32];
    for (i, item) in env.iter().take(ecount).enumerate() {
        env_ptrs[i] = cursor;
        if !aspace.write_user_bytes(cursor as u64, item) {
            return None;
        }
        cursor += item.len();
        if !aspace.write_user_bytes(cursor as u64, &[0]) {
            return None;
        }
        cursor += 1;
    }
    let rsp = (str_start - words * 8) & !15usize;
    if !aspace.write_user_bytes(rsp as u64, &(count as u64).to_le_bytes()) {
        return None;
    }
    let mut off = rsp + 8;
    for i in 0..count {
        if !aspace.write_user_bytes(off as u64, &(ptrs[i] as u64).to_le_bytes()) {
            return None;
        }
        off += 8;
    }
    if !aspace.write_user_bytes(off as u64, &0u64.to_le_bytes()) {
        return None;
    }
    off += 8;
    for i in 0..ecount {
        if !aspace.write_user_bytes(off as u64, &(env_ptrs[i] as u64).to_le_bytes()) {
            return None;
        }
        off += 8;
    }
    if !aspace.write_user_bytes(off as u64, &0u64.to_le_bytes()) {
        return None;
    }
    off += 8;
    for &(kind, value) in aux {
        if !aspace.write_user_bytes(off as u64, &kind.to_le_bytes()) {
            return None;
        }
        if !aspace.write_user_bytes((off + 8) as u64, &value.to_le_bytes()) {
            return None;
        }
        off += 16;
    }
    // AT_RANDOM для glibc, потом at_null закрывает auxv
    if !aspace.write_user_bytes(off as u64, &25u64.to_le_bytes()) {
        return None;
    }
    if !aspace.write_user_bytes((off + 8) as u64, &(rand_addr as u64).to_le_bytes()) {
        return None;
    }
    off += 16;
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
    spawn_program_args_env(aspace, image, path, qos, args, &DEFAULT_ENV, inherit_from)
}

fn build_user_space(
    aspace: &mut AddressSpace,
    image: &[u8],
    path: &str,
    args: &[&[u8]],
    env: &[&[u8]],
) -> Option<(u64, u64, bool)> {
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
    let linux = is_linux_abi(image);
    // linux abi: auxv нужен glibc и busybox, иначе старт читает мусор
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
        (16, 0),   // AT_HWCAP: базовый набор без расширений
        (17, 100), // AT_CLKTCK
        (23, 0),
        (26, 0),   // AT_HWCAP2
    ];
    let active_env = if env.is_empty() { &DEFAULT_ENV[..] } else { env };
    let user_rsp = match setup_argv(aspace, argv, active_env, &aux) {
        Some(rsp) => rsp,
        None => {
            crate::serial::send_string("[LOADER] Failed to build argv\n");
            return None;
        }
    };
    Some((program.entry_point, user_rsp, linux))
}

/// Готовит новое адресное пространство для execve: возвращает (pml4, entry, rsp, linux_abi).
/// Владелец pml4, это вызывающий код; при ошибке он освобождается здесь.
pub(crate) fn load_exec_image(
    image: &[u8],
    path: &str,
    args: &[&[u8]],
    env: &[&[u8]],
) -> Option<(u64, u64, u64, bool)> {
    let mut aspace = AddressSpace::new()?;
    match build_user_space(&mut aspace, image, path, args, env) {
        Some((entry, rsp, linux)) => {
            let cr3 = aspace.pml4_phys();
            core::mem::forget(aspace);
            Some((cr3, entry, rsp, linux))
        }
        None => {
            let cr3 = aspace.pml4_phys();
            core::mem::forget(aspace);
            crate::vmm::destroy_pml4(cr3);
            None
        }
    }
}

pub(crate) fn spawn_program_args_env(
    aspace: &mut AddressSpace,
    image: &[u8],
    path: &str,
    qos: Qos,
    args: &[&[u8]],
    env: &[&[u8]],
    inherit_from: Option<usize>,
) -> Option<u64> {
    let (entry_point, user_rsp, linux) = build_user_space(aspace, image, path, args, env)?;

    let base_frame = match crate::memory::allocate_contiguous_frames(KERNEL_STACK_PAGES) {
        Some(frame) => frame,
        None => return None,
    };
    let base = base_frame.start_address().as_u64();
    let kernel_stack_base = crate::memory::phys_to_virt(base);

    let name = path.rsplit('/').next().unwrap_or("user");
    let pid = sched::spawn_user(
        aspace.pml4_phys(),
        entry_point,
        user_rsp,
        kernel_stack_base,
        KERNEL_STACK_PAGES,
        qos,
        name.as_bytes(),
    );
    if pid.is_none() {
        for index in 0..KERNEL_STACK_PAGES {
            let frame = crate::memory::frame_containing(base + (index as u64) * 4096);
            crate::memory::deallocate_frame(frame);
        }
    } else if let Some(pid) = pid {
        crate::syscall::init_task_fds_for_pid(pid, inherit_from);
        if linux {
            sched::set_task_linux_abi(pid, true);
        }
    }
    pid
}
