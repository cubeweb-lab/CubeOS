// Базовый потоковый ввод-вывод C (stdio.h): putchar, puts, getchar и FILE*.
// Редактировал: CubeDev

use crate::errno::{set_errno, EBADF, EFAULT, ENOMEM};
use crate::fcntl::{open, O_APPEND, O_CREAT, O_RDONLY, O_RDWR, O_TRUNC, O_WRONLY};
use crate::stdlib::{free, malloc};
use crate::string::strlen;
use crate::unistd::{close, lseek, read, write, SEEK_CUR, STDIN_FILENO, STDOUT_FILENO};

pub const EOF: i32 = -1;

/// Дескриптор буферизуемого файлового потока FILE
/// Редактировал: CubeDev
#[repr(C)]
pub struct File {
    pub fd: i32,
    pub error: i32,
    pub eof: i32,
    /// Отложенный символ из ungetc (значение + 1, 0 — пусто).
    pub ungetc: i32,
    /// 1, если поток владеет дескриптором и должен закрыть его.
    pub owns_fd: i32,
}


/// Выводит один символ в stdout
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn putchar(c: i32) -> i32 {
    let byte = [c as u8];
    let ret = unsafe { write(STDOUT_FILENO, byte.as_ptr(), 1) };
    if ret == 1 { c & 0xFF } else { EOF }
}


/// Выводит C-строку в stdout с переводом строки
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn puts(s: *const u8) -> i32 {
    if s.is_null() {
        set_errno(EFAULT);
        return EOF;
    }

    let len = strlen(s);
    if write(STDOUT_FILENO, s, len) < 0 {
        return EOF;
    }

    if putchar(b'\n' as i32) == EOF {
        return EOF;
    }

    0
}


/// Читает один символ из stdin
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn getchar() -> i32 {
    let mut byte = [0u8; 1];
    let ret = unsafe { read(STDIN_FILENO, byte.as_mut_ptr(), 1) };
    if ret == 1 { byte[0] as i32 } else { EOF }
}


/// Открывает файл в виде потока FILE* по режиму ("r", "w", "a", "r+", "w+")
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn fopen(path: *const u8, mode: *const u8) -> *mut File {
    if path.is_null() || mode.is_null() {
        set_errno(EFAULT);
        return core::ptr::null_mut();
    }

    let m0 = *mode;
    let m1 = if m0 != 0 { *mode.add(1) } else { 0 };
    let plus = m1 == b'+';

    let flags = match m0 {
        b'r' => {
            if plus { O_RDWR } else { O_RDONLY }
        }
        b'w' => {
            let base = if plus { O_RDWR } else { O_WRONLY };
            base | O_CREAT | O_TRUNC
        }
        b'a' => {
            let base = if plus { O_RDWR } else { O_WRONLY };
            base | O_CREAT | O_APPEND
        }
        _ => {
            set_errno(crate::errno::EINVAL);
            return core::ptr::null_mut();
        }
    };

    let fd = open(path, flags as i32);
    if fd < 0 {
        return core::ptr::null_mut();
    }

    let stream = malloc(core::mem::size_of::<File>()) as *mut File;
    if stream.is_null() {
        close(fd);
        set_errno(ENOMEM);
        return core::ptr::null_mut();
    }

    (*stream).fd = fd;
    (*stream).error = 0;
    (*stream).eof = 0;
    (*stream).ungetc = 0;
    (*stream).owns_fd = 1;
    stream
}


/// Читает `nmemb` элементов по `size` байт из потока `stream`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn fread(
    ptr: *mut u8,
    size: usize,
    nmemb: usize,
    stream: *mut File,
) -> usize {
    if ptr.is_null() || stream.is_null() || size == 0 || nmemb == 0 {
        return 0;
    }

    let total = size * nmemb;
    let ret = read((*stream).fd, ptr, total);
    if ret < 0 {
        (*stream).error = 1;
        return 0;
    }

    if ret == 0 {
        (*stream).eof = 1;
        return 0;
    }

    (ret as usize) / size
}


/// Записывает `nmemb` элементов по `size` байт в поток `stream`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn fwrite(
    ptr: *const u8,
    size: usize,
    nmemb: usize,
    stream: *mut File,
) -> usize {
    if ptr.is_null() || stream.is_null() || size == 0 || nmemb == 0 {
        return 0;
    }

    let total = size * nmemb;
    let ret = write((*stream).fd, ptr, total);
    if ret < 0 {
        (*stream).error = 1;
        return 0;
    }

    (ret as usize) / size
}


/// Перемещает позицию в потоке `stream`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn fseek(stream: *mut File, offset: isize, whence: i32) -> i32 {
    if stream.is_null() {
        set_errno(EBADF);
        return -1;
    }

    let ret = lseek((*stream).fd, offset, whence);
    if ret < 0 {
        (*stream).error = 1;
        return -1;
    }

    (*stream).eof = 0;
    0
}


/// Возвращает текущую позицию в потоке `stream`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn ftell(stream: *mut File) -> isize {
    if stream.is_null() {
        set_errno(EBADF);
        return -1;
    }

    lseek((*stream).fd, 0, SEEK_CUR)
}


/// Закрывает файловый поток `stream` и освобождает память
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn fclose(stream: *mut File) -> i32 {
    if stream.is_null() {
        set_errno(EBADF);
        return EOF;
    }

    let owns = (*stream).owns_fd != 0;
    if !owns {
        // stdin/stdout/stderr — статические потоки, их нельзя освобождать.
        return 0;
    }
    let ret = close((*stream).fd);
    free(stream as *mut u8);
    if ret < 0 { EOF } else { 0 }
}


/// Переименовывает файл
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn rename(oldpath: *const u8, newpath: *const u8) -> i32 {
    if oldpath.is_null() || newpath.is_null() {
        set_errno(EFAULT);
        return -1;
    }
    let old_len = strlen(oldpath);
    let new_len = strlen(newpath);
    let old = core::slice::from_raw_parts(oldpath, old_len);
    let new = core::slice::from_raw_parts(newpath, new_len);
    crate::errno::check_syscall(cube_syscall::rename(old, new)) as i32
}

/// Удаляет файл
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn remove(path: *const u8) -> i32 {
    crate::unistd::unlink(path)
}
