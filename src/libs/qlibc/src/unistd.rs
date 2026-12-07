// POSIX-функции ввода-вывода, директорий и процессов (unistd.h).
// Редактировал: CubeDev

use crate::errno::{check_syscall, set_errno, EFAULT};
use crate::string::strlen;

pub const STDIN_FILENO:  i32 = 0;
pub const STDOUT_FILENO: i32 = 1;
pub const STDERR_FILENO: i32 = 2;

pub const SEEK_SET: i32 = 0;
pub const SEEK_CUR: i32 = 1;
pub const SEEK_END: i32 = 2;


/// Читает до `count` байт из файлового дескриптора `fd`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn read(fd: i32, buf: *mut u8, count: usize) -> isize {
    if fd < 0 || buf.is_null() {
        set_errno(EFAULT);
        return -1;
    }

    let slice = core::slice::from_raw_parts_mut(buf, count);
    check_syscall(cube_syscall::read(fd as usize, slice))
}


/// Записывает до `count` байт в файловый дескриптор `fd`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn write(fd: i32, buf: *const u8, count: usize) -> isize {
    if fd < 0 || buf.is_null() {
        set_errno(EFAULT);
        return -1;
    }

    let slice = core::slice::from_raw_parts(buf, count);
    check_syscall(cube_syscall::write(fd as usize, slice))
}


/// Закрывает файловый дескриптор `fd`
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn close(fd: i32) -> i32 {
    if fd < 0 {
        set_errno(crate::errno::EBADF);
        return -1;
    }

    check_syscall(cube_syscall::close(fd as usize)) as i32
}


/// Перемещает смещение в открытом файле
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn lseek(fd: i32, offset: isize, whence: i32) -> isize {
    if fd < 0 || whence < 0 {
        set_errno(crate::errno::EBADF);
        return -1;
    }

    check_syscall(cube_syscall::lseek(fd as usize, offset, whence as usize))
}


/// Получает путь текущей рабочей директории в буфер `buf`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn getcwd(buf: *mut u8, size: usize) -> *mut u8 {
    if buf.is_null() || size == 0 {
        set_errno(crate::errno::EINVAL);
        return core::ptr::null_mut();
    }

    let slice = core::slice::from_raw_parts_mut(buf, size);
    let ret = cube_syscall::getcwd(slice);
    if ret < 0 {
        set_errno((-ret) as i32);
        return core::ptr::null_mut();
    }

    let len = (ret as usize).min(size - 1);
    *buf.add(len) = 0;
    buf
}


/// Меняет текущую рабочую директорию
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn chdir(path: *const u8) -> i32 {
    if path.is_null() {
        set_errno(EFAULT);
        return -1;
    }

    let len = strlen(path);
    let slice = core::slice::from_raw_parts(path, len);
    check_syscall(cube_syscall::chdir(slice)) as i32
}


/// Удаляет файл по пути
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn unlink(path: *const u8) -> i32 {
    if path.is_null() {
        set_errno(EFAULT);
        return -1;
    }

    let len = strlen(path);
    let slice = core::slice::from_raw_parts(path, len);
    check_syscall(cube_syscall::unlink(slice)) as i32
}


/// Возвращает идентификатор текущего процесса
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn getpid() -> i32 {
    cube_syscall::getpid() as i32
}


/// Приостанавливает выполнение на `seconds` секунд
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn sleep(seconds: u32) -> u32 {
    let req = cube_syscall::TimeSpec {
        tv_sec: seconds as i64,
        tv_nsec: 0,
    };
    let _ = cube_syscall::nanosleep(&req, None);
    0
}


/// Приостанавливает выполнение на `usec` микросекунд
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn usleep(usec: u32) -> i32 {
    let req = cube_syscall::TimeSpec {
        tv_sec: (usec / 1_000_000) as i64,
        tv_nsec: ((usec % 1_000_000) as i64) * 1000,
    };
    check_syscall(cube_syscall::nanosleep(&req, None)) as i32
}


/// Немедленно завершает текущий процесс с кодом `status`
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn _exit(status: i32) -> ! {
    cube_syscall::exit(status as usize)
}


/// Создаёт однонаправленный канал (pipefd[0] — чтение, pipefd[1] — запись)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pipe(pipefd: *mut i32) -> i32 {
    if pipefd.is_null() {
        set_errno(EFAULT);
        return -1;
    }

    let arr = &mut *(pipefd as *mut [i32; 2]);
    check_syscall(cube_syscall::pipe(arr)) as i32
}


/// Дублирует файловый дескриптор в первый свободный номер
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn dup(oldfd: i32) -> i32 {
    if oldfd < 0 {
        set_errno(crate::errno::EBADF);
        return -1;
    }

    check_syscall(cube_syscall::dup(oldfd as usize)) as i32
}


/// Дублирует файловый дескриптор `oldfd` в `newfd`
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn dup2(oldfd: i32, newfd: i32) -> i32 {
    if oldfd < 0 || newfd < 0 {
        set_errno(crate::errno::EBADF);
        return -1;
    }

    check_syscall(cube_syscall::dup2(oldfd as usize, newfd as usize)) as i32
}


/// Возвращает идентификатор родительского процесса
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn getppid() -> i32 {
    cube_syscall::getppid() as i32
}


/// Создаёт дочерний процесс (копию текущего адресного пространства)
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn fork() -> i32 {
    check_syscall(cube_syscall::fork()) as i32
}


/// Заменяет текущий процесс новым исполняемым файлом по пути `path`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn execv(path: *const u8, _argv: *const *const u8) -> i32 {
    if path.is_null() {
        set_errno(EFAULT);
        return -1;
    }

    let len = strlen(path);
    let slice = core::slice::from_raw_parts(path, len);
    check_syscall(cube_syscall::execve(slice)) as i32
}


/// Ожидает завершения дочернего процесса
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32 {
    let st_opt = if status.is_null() { None } else { Some(&mut *status) };
    check_syscall(cube_syscall::waitpid(pid as isize, st_opt, options as usize)) as i32
}


/// Внутренний мост для getdents из C sysroot
/// Редактировал: CubeDev
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn __cube_getdents(fd: i32, buf: *mut u8, len: usize) -> isize {
    if fd < 0 || buf.is_null() {
        return -1;
    }
    let slice = core::slice::from_raw_parts_mut(buf, len);
    check_syscall(cube_syscall::getdents(fd as usize, slice))
}


/// Внутренний мост для mmap из C sysroot
/// Редактировал: CubeDev
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn __cube_mmap(addr: usize, len: usize, prot: i32, flags: i32, fd: i32) -> isize {
    cube_syscall::mmap(addr, len, prot as usize, flags as usize, fd as isize)
}


/// Внутренний мост для munmap из C sysroot
/// Редактировал: CubeDev
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn __cube_munmap(addr: usize, len: usize) -> i32 {
    check_syscall(cube_syscall::munmap(addr, len)) as i32
}
