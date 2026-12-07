// src/cube_core/loader.rs — загрузчик программ
use crate::elf;
use crate::fs::FSManager;
use crate::ata::AtaDrive;
use crate::vmm::{self, AddressSpace};

/*static mut PROGRAM_BUF: [u8; 65536] = [0; 65536];*/
// Закомментировал: CubeDev
// Буфер загрузки ELF расширен до 2 МБ для поддержки крупных C-программ и BusyBox
// Редактировал: CubeDev
static mut PROGRAM_BUF: [u8; 2 * 1024 * 1024] = [0; 2 * 1024 * 1024];

const USER_STACK_TOP: u64 = 0x0000_0090_0000_0000;
const USER_STACK_PAGES: u64 = 4;

// Passed to the program in rdi; the layout must match KernelApi in the userland program.
#[repr(C)]
pub struct KernelApi {
    pub putc: extern "C" fn(u8),
    pub clear: extern "C" fn(),
}

static KERNEL_API: KernelApi = KernelApi {
    putc: crate::vesa_log::console_putc,
    clear: crate::vesa_log::console_clear,
};

pub fn exec(ata: &AtaDrive, fs: &FSManager, path: &str) -> bool {
    crate::serial::send_string("[LOADER] Loading: ");
    crate::serial::send_string(path);
    crate::serial::send_string("\n");

    unsafe {
        let size = match fs.read_file(ata, path, &mut PROGRAM_BUF) {
            Some(s) => {
                crate::serial::send_string("[LOADER] Read ");
                let mut num_buf = [0u8; 20];
                let mut n = s;
                let mut i = 20;
                while n > 0 { i -= 1; num_buf[i] = (n % 10) as u8 + b'0'; n /= 10; }
                crate::serial::send_string(core::str::from_utf8(&num_buf[i..]).unwrap_or("?"));
                crate::serial::send_string(" bytes\n");
                s
            },
            None => {
                crate::serial::send_string("[LOADER] ERROR: File not found!\n");
                return false;
            }
        };

        if size == 0 {
            crate::serial::send_string("[LOADER] ERROR: File is empty!\n");
            return false;
        }

        // Проверяем ELF magic
        if PROGRAM_BUF[0] != 0x7F || PROGRAM_BUF[1] != b'E' || PROGRAM_BUF[2] != b'L' || PROGRAM_BUF[3] != b'F' {
            crate::serial::send_string("[LOADER] ERROR: Not a valid ELF file!\n");
            return false;
        }

        crate::serial::send_string("[LOADER] Valid ELF detected\n");

        let mut space = match AddressSpace::new() {
            Some(s) => s,
            None => {
                crate::serial::send_string("[LOADER] ERROR: out of memory for address space\n");
                return false;
            }
        };

        let program = match elf::load_elf(&PROGRAM_BUF[..size], &mut space) {
            Some(p) => p,
            None => {
                crate::serial::send_string("[LOADER] ERROR: ELF load failed\n");
                space.destroy();
                return false;
            }
        };

        crate::serial::send_string("[LOADER] Entry: 0x");
        let mut hex_buf = [0u8; 16];
        for i in 0..16 {
            let nibble = ((program.entry_point >> ((15 - i) * 4)) & 0xF) as u8;
            hex_buf[i] = if nibble < 10 { b'0' + nibble } else { b'A' + nibble - 10 };
        }
        crate::serial::send_string(core::str::from_utf8(&hex_buf).unwrap_or("?"));
        crate::serial::send_string("\n");

        crate::serial::send_string("[LOADER] Jumping...\n");

        crate::vesa_log::console_reset();
        crate::syscall::reset_process_memory();

        // Выделяем пользовательский стек (16 КБ) и кладём argc/argv/envp по SysV ABI
        // Редактировал: CubeDev
        for p in 1..=USER_STACK_PAGES {
            let page_va = USER_STACK_TOP - p * 4096;
            if space.map_user_zeroed(page_va, true).is_none() {
                crate::serial::send_string("[LOADER] ERROR: out of memory for user stack\n");
                space.destroy();
                return false;
            }
        }

        space.activate();

        // Кладём строку пути (argv[0]) и таблицу argc=1, argv[0], NULL, envp=NULL
        let mut sp = USER_STACK_TOP;
        let path_bytes = path.as_bytes();
        let str_len = path_bytes.len().min(127) + 1;
        sp -= (str_len as u64 + 15) & !15;
        let argv0_ptr = sp;
        core::ptr::copy_nonoverlapping(path_bytes.as_ptr(), argv0_ptr as *mut u8, str_len - 1);
        *((argv0_ptr as *mut u8).add(str_len - 1)) = 0;

        // Выравниваем стек и пишем [argc=1, argv0_ptr, 0, 0]
        sp -= 32;
        let stk = sp as *mut u64;
        *stk.add(0) = 1;         // argc
        *stk.add(1) = argv0_ptr; // argv[0]
        *stk.add(2) = 0;         // argv[1] = NULL
        *stk.add(3) = 0;         // envp[0] = NULL

        /*let entry: extern "C" fn(*const KernelApi) = core::mem::transmute(program.entry_point);
        space.activate();
        entry(&KERNEL_API);*/
        // Закомментировал: CubeDev
        // Запуск программы в Ring 3 через iretq
        core::mem::forget(space);
        crate::ring3::enter_ring3_with_arg(
            program.entry_point,
            sp,
            &KERNEL_API as *const KernelApi as u64,
        );

        /*vmm::load_cr3(vmm::kernel_cr3());
        space.destroy();*/
        // Закомментировал: CubeDev
    }

    false
}
