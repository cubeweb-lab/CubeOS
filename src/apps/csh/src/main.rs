#![no_std]
#![no_main]

use core::arch::asm;

// Must match KernelApi in src/cube_core/loader.rs; the kernel passes it in rdi.
#[repr(C)]
struct KernelApi {
    putc: extern "C" fn(u8),
    clear: extern "C" fn(),
}

static mut API: *const KernelApi = core::ptr::null();

// Простой вывод в Serial (COM1)
fn serial_out(byte: u8) {
    unsafe { asm!("out dx, al", in("dx") 0x3F8u16, in("al") byte) };
}

fn console_putc(byte: u8) {
    unsafe {
        if !API.is_null() {
            ((*API).putc)(byte);
        }
    }
}

fn console_clear() {
    serial_only("\x1B[2J\x1B[H");
}

fn out_byte(byte: u8) {
    /*serial_out(byte);
    console_putc(byte);*/
    // Закомментировал: CubeDev
    // В Ring 3 вывод идёт через системный вызов SYS_WRITE (пишет и в serial, и на экран VESA)
    // Редактировал: CubeDev
    let buf = [byte];
    let _ = cube_syscall::write(cube_syscall::STDOUT, &buf);
}

/// Печатает целое число i64 в консоль и serial
/// Редактировал: CubeDev
fn print_i64(mut val: i64) {
    if val < 0 {
        out_byte(b'-');
        val = val.wrapping_neg();
    }
    let mut buf = [0u8; 20];
    let mut idx = buf.len();
    if val == 0 {
        idx -= 1;
        buf[idx] = b'0';
    } else {
        while val > 0 && idx > 0 {
            idx -= 1;
            buf[idx] = b'0' + (val % 10) as u8;
            val /= 10;
        }
    }
    for &b in &buf[idx..] {
        out_byte(b);
    }
}

/// Печатает число с плавающей точкой с точностью до 4 знаков после запятой
/// Редактировал: CubeDev
fn print_f64(val: f64) {
    if val.is_nan() {
        serial_print("NaN");
        return;
    }
    let scaled = libm::round(val * 10000.0) as i64;
    let abs_scaled = if scaled < 0 {
        out_byte(b'-');
        scaled.wrapping_neg()
    } else {
        scaled
    };
    let int_part = abs_scaled / 10000;
    let frac_part = abs_scaled % 10000;
    print_i64(int_part);
    out_byte(b'.');
    out_byte(b'0' + ((frac_part / 1000) % 10) as u8);
    out_byte(b'0' + ((frac_part / 100) % 10) as u8);
    out_byte(b'0' + ((frac_part / 10) % 10) as u8);
    out_byte(b'0' + (frac_part % 10) as u8);
}

fn serial_print(s: &str) {
    for byte in s.bytes() {
        if byte == b'\n' {
            serial_out(b'\r');
        }
        out_byte(byte);
    }
}

// For ANSI sequences that only a serial terminal understands
fn serial_only(s: &str) {
    for byte in s.bytes() {
        serial_out(byte);
    }
}

// Port 0x60 keeps returning the last scancode when empty, so only read it when port 0x64 reports data
fn keyboard_read() -> Option<u8> {
    let status: u8;
    unsafe { asm!("in al, 0x64", out("al") status) };
    if status & 0x01 == 0 {
        return None;
    }
    let sc: u8;
    unsafe { asm!("in al, 0x60", out("al") sc) };
    Some(sc)
}

// Простая таблица сканкодов → ASCII (только буквы и цифры)
fn scancode_to_ascii(sc: u8) -> Option<u8> {
    match sc {
        0x02 => Some(b'1'), 0x03 => Some(b'2'), 0x04 => Some(b'3'),
        0x05 => Some(b'4'), 0x06 => Some(b'5'), 0x07 => Some(b'6'),
        0x08 => Some(b'7'), 0x09 => Some(b'8'), 0x0A => Some(b'9'),
        0x0B => Some(b'0'),
        0x10 => Some(b'q'), 0x11 => Some(b'w'), 0x12 => Some(b'e'),
        0x13 => Some(b'r'), 0x14 => Some(b't'), 0x15 => Some(b'y'),
        0x16 => Some(b'u'), 0x17 => Some(b'i'), 0x18 => Some(b'o'),
        0x19 => Some(b'p'),
        0x1E => Some(b'a'), 0x1F => Some(b's'), 0x20 => Some(b'd'),
        0x21 => Some(b'f'), 0x22 => Some(b'g'), 0x23 => Some(b'h'),
        0x24 => Some(b'j'), 0x25 => Some(b'k'), 0x26 => Some(b'l'),
        0x2C => Some(b'z'), 0x2D => Some(b'x'), 0x2E => Some(b'c'),
        0x2F => Some(b'v'), 0x30 => Some(b'b'), 0x31 => Some(b'n'),
        0x32 => Some(b'm'),
        0x1C => Some(b'\n'),  // Enter
        0x0E => Some(b'\x08'), // Backspace
        0x39 => Some(b' '),    // Space
        _ => None,
    }
}

#[no_mangle]
pub extern "C" fn _start(api: *const KernelApi) -> ! {
    unsafe { API = api };
    serial_print("\n");
    serial_print("========================================\n");
    serial_print("  CubeOS Shell v0.1 (csh)\n");
    serial_print("========================================\n");
    serial_print("Type 'help' for commands, 'exit' to quit\n\n");

    let mut cmd_buf = [0u8; 256];
    let mut cmd_len = 0;

    loop {
        // Выводим приглашение
        serial_print("root@cubeos # ");

        // Читаем команду
        cmd_len = 0;
        loop {
            let sc = match keyboard_read() {
                Some(sc) => sc,
                None => continue,
            };

            // Игнорируем отпускание клавиш
            if sc & 0x80 != 0 {
                continue;
            }

            if let Some(ch) = scancode_to_ascii(sc) {
                if ch == b'\n' {
                    out_byte(b'\n');
                    break;
                } else if ch == b'\x08' {
                    // Backspace
                    if cmd_len > 0 {
                        cmd_len -= 1;
                        serial_print("\x08 \x08");
                    }
                } else if cmd_len < 255 {
                    cmd_buf[cmd_len] = ch;
                    cmd_len += 1;
                    out_byte(ch);
                }
            }
        }

        // Парсим команду
        let cmd = core::str::from_utf8(&cmd_buf[..cmd_len]).unwrap_or("");
        let cmd = cmd.trim();

        match cmd {
            "help" => {
                serial_print("Available commands:\n");
                serial_print("  help     - show this help\n");
                serial_print("  echo     - print text\n");
                serial_print("  sqrt <n> - compute sqrt(n) via libm\n");
                serial_print("  clear    - clear screen\n");
                serial_print("  exit     - exit shell\n");
                serial_print("\n");
            }
            _ if cmd.starts_with("sqrt ") => {
                // Парсинг аргумента через libc::stdlib::strtol и вычисление через libm::sqrt
                // Редактировал: CubeDev
                let arg = cmd[5..].trim();
                let mut arg_buf = [0u8; 64];
                let copy_len = arg.len().min(63);
                arg_buf[..copy_len].copy_from_slice(&arg.as_bytes()[..copy_len]);
                let num = unsafe { qlibc::stdlib::strtol(arg_buf.as_ptr(), core::ptr::null_mut(), 10) };
                print_f64(libm::sqrt(num as f64));
                serial_print("\n");
            }
            "clear" => {
                // ANSI clears a serial terminal; the framebuffer console clears through the kernel API
                serial_only("\x1B[2J\x1B[H");
                console_clear();
            }
            "exit" => {
                serial_print("Goodbye!\n");
                /*loop { unsafe { asm!("cli; hlt") } }*/
                // Закомментировал: CubeDev
                qlibc::stdlib::exit(0);
            }
            _ if cmd.starts_with("echo ") => {
                let text = &cmd[5..];
                serial_print(text);
                serial_print("\n");
            }
            "" => {}
            _ => {
                serial_print("Unknown command: ");
                serial_print(cmd);
                serial_print("\n");
            }
        }
    }
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    serial_print("\n[CSH] PANIC!\n");
    loop { unsafe { asm!("cli; hlt") } }
}
