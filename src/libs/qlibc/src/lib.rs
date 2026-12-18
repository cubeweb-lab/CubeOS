// Базовая POSIX-ориентированная библиотека C (libc) для CubeOS (#![no_std]).
// Объединяет errno, string, ctype, stdlib (malloc/free поверх mmap), unistd, fcntl/stat, time и stdio.
// Редактировал: CubeDev

#![no_std]
#![allow(static_mut_refs)]

pub mod coro;
pub mod ctype;
pub mod errno;
pub mod fcntl;
pub mod locale;
pub mod net;
pub mod pthread;
pub mod regex;
pub mod sched;
pub mod search;
pub mod semaphore;
pub mod signal;
pub mod stdio;
pub mod stdlib;
pub mod string;
pub mod strings;
pub mod time;
pub mod unistd;
pub mod wchar;
pub mod wctype;

// Реэкспорт математической библиотеки libm как части стандартного окружения C
pub use libm;

#[cfg(feature = "standalone")]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    cube_syscall::exit(134)
}
