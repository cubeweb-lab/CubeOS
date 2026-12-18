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

pub(crate) const PATH_BUF_MAX: usize = 256;
const MAX_TRACKED_FDS: usize = 64;
const MAX_SYMLINKS: usize = 32;
const HOSTNAME_MAX: usize = 64;

struct HostName {
    len: usize,
    bytes: [u8; HOSTNAME_MAX],
}

const fn default_hostname() -> HostName {
    let mut bytes = [0u8; HOSTNAME_MAX];
    let name = b"cubeos";
    let mut i = 0;
    while i < name.len() {
        bytes[i] = name[i];
        i += 1;
    }
    HostName { len: name.len(), bytes }
}

static mut HOSTNAME: HostName = default_hostname();

#[derive(Copy, Clone)]
struct FdPath {
    used: bool,
    len: usize,
    path: [u8; PATH_BUF_MAX],
}

impl FdPath {
    const fn new() -> Self {
        Self { used: false, len: 0, path: [0; PATH_BUF_MAX] }
    }
}

static mut FD_PATHS: [FdPath; MAX_TRACKED_FDS] = [FdPath::new(); MAX_TRACKED_FDS];

#[derive(Copy, Clone)]
struct SymlinkEntry {
    used: bool,
    link_len: usize,
    target_len: usize,
    link: [u8; PATH_BUF_MAX],
    target: [u8; PATH_BUF_MAX],
}

impl SymlinkEntry {
    const fn new() -> Self {
        Self {
            used: false,
            link_len: 0,
            target_len: 0,
            link: [0; PATH_BUF_MAX],
            target: [0; PATH_BUF_MAX],
        }
    }
}

static mut SYMLINKS: [SymlinkEntry; MAX_SYMLINKS] = [SymlinkEntry::new(); MAX_SYMLINKS];

/// Запоминает путь, связанный с открытым дескриптором (для ftruncate/fchdir).
pub(crate) unsafe fn fd_record_path(fd: i32, path: &[u8]) {
    if fd < 0 || fd as usize >= MAX_TRACKED_FDS || path.len() >= PATH_BUF_MAX {
        return;
    }
    let slot = &mut FD_PATHS[fd as usize];
    slot.path[..path.len()].copy_from_slice(path);
    slot.len = path.len();
    slot.used = true;
}

pub(crate) fn fd_clear_path(fd: i32) {
    if fd >= 0 && (fd as usize) < MAX_TRACKED_FDS {
        unsafe {
            FD_PATHS[fd as usize].used = false;
            FD_PATHS[fd as usize].len = 0;
        }
    }
}

pub(crate) fn fd_copy_path(oldfd: i32, newfd: i32) {
    if oldfd < 0 || newfd < 0
        || oldfd as usize >= MAX_TRACKED_FDS
        || newfd as usize >= MAX_TRACKED_FDS
    {
        return;
    }
    unsafe {
        FD_PATHS[newfd as usize] = FD_PATHS[oldfd as usize];
    }
}

pub(crate) unsafe fn fd_get_path(fd: i32, out: &mut [u8; PATH_BUF_MAX]) -> Option<usize> {
    if fd < 0 || fd as usize >= MAX_TRACKED_FDS {
        return None;
    }
    let slot = &FD_PATHS[fd as usize];
    if !slot.used || slot.len > PATH_BUF_MAX {
        return None;
    }
    out[..slot.len].copy_from_slice(&slot.path[..slot.len]);
    Some(slot.len)
}

unsafe fn find_symlink(path: &[u8]) -> Option<usize> {
    for i in 0..MAX_SYMLINKS {
        let e = &SYMLINKS[i];
        if e.used && e.link_len == path.len() && &e.link[..e.link_len] == path {
            return Some(i);
        }
    }
    None
}

/// Разрешает цепочку symlink-путей в in-process таблице.
pub(crate) unsafe fn resolve_symlinks(
    path: &[u8],
    out: &mut [u8; PATH_BUF_MAX],
) -> Result<usize, i32> {
    if path.len() >= PATH_BUF_MAX {
        return Err(crate::errno::ENAMETOOLONG);
    }
    out[..path.len()].copy_from_slice(path);
    let mut len = path.len();
    for _ in 0..8 {
        let idx = match find_symlink(&out[..len]) {
            Some(i) => i,
            None => return Ok(len),
        };
        let tlen = SYMLINKS[idx].target_len;
        let mut tmp = [0u8; PATH_BUF_MAX];
        let target_slice = &SYMLINKS[idx].target[..tlen];
        let absolute = target_slice.first() == Some(&b'/') || !out[..len].contains(&b'/');
        let new_len;
        if absolute {
            if tlen >= PATH_BUF_MAX {
                return Err(crate::errno::ENAMETOOLONG);
            }
            tmp[..tlen].copy_from_slice(target_slice);
            new_len = tlen;
        } else {
            let sep = match out[..len].iter().rposition(|&b| b == b'/') {
                Some(s) => s,
                None => 0,
            };
            let prefix_len = sep + 1;
            if prefix_len + tlen >= PATH_BUF_MAX {
                return Err(crate::errno::ENAMETOOLONG);
            }
            tmp[..prefix_len].copy_from_slice(&out[..prefix_len]);
            tmp[prefix_len..prefix_len + tlen].copy_from_slice(target_slice);
            new_len = prefix_len + tlen;
        }
        out[..new_len].copy_from_slice(&tmp[..new_len]);
        len = new_len;
    }
    Err(crate::errno::ELOOP)
}

/// Возвращает длину цели symlink по пути (если путь является symlink).
pub(crate) unsafe fn symlink_target_len(path: &[u8]) -> Option<usize> {
    find_symlink(path).map(|i| SYMLINKS[i].target_len)
}

/// Копирует цель symlink в буфер и возвращает её длину.
pub(crate) unsafe fn symlink_copy_target(path: &[u8], out: &mut [u8]) -> Option<usize> {
    let idx = find_symlink(path)?;
    let len = SYMLINKS[idx].target_len.min(out.len());
    out[..len].copy_from_slice(&SYMLINKS[idx].target[..len]);
    Some(SYMLINKS[idx].target_len)
}

unsafe fn remove_symlink(path: &[u8]) -> bool {
    if let Some(i) = find_symlink(path) {
        SYMLINKS[i].used = false;
        SYMLINKS[i].link_len = 0;
        SYMLINKS[i].target_len = 0;
        true
    } else {
        false
    }
}

unsafe fn truncate_path_impl(path: &[u8], length: i64) -> i32 {
    if length < 0 {
        set_errno(crate::errno::EINVAL);
        return -1;
    }
    let new_size = length as usize;
    if new_size > 16 * 1024 * 1024 {
        set_errno(crate::errno::ENOMEM);
        return -1;
    }
    let mut st = cube_syscall::KernelStat::default();
    if check_syscall(cube_syscall::stat(path, &mut st)) < 0 {
        return -1;
    }
    let mode = st.st_mode & 0o170000;
    if mode != 0o100000 {
        set_errno(if mode == 0o040000 { crate::errno::EISDIR } else { crate::errno::EINVAL });
        return -1;
    }
    let old_size = st.st_size as usize;
    if old_size == new_size {
        return 0;
    }

    let buf = crate::stdlib::malloc(if new_size == 0 { 1 } else { new_size }) as *mut u8;
    if buf.is_null() {
        set_errno(crate::errno::ENOMEM);
        return -1;
    }
    crate::string::memset(buf, 0, new_size);

    if old_size > 0 && new_size > 0 {
        let fd = cube_syscall::open(path, crate::fcntl::O_RDONLY as usize);
        if fd < 0 {
            check_syscall(fd);
            crate::stdlib::free(buf);
            return -1;
        }
        let to_read = old_size.min(new_size);
        let mut got = 0usize;
        let mut failed = false;
        while got < to_read {
            let slice = core::slice::from_raw_parts_mut(buf.add(got), to_read - got);
            let r = cube_syscall::read(fd as usize, slice);
            if r < 0 {
                check_syscall(r);
                failed = true;
                break;
            }
            if r == 0 {
                break;
            }
            got += r as usize;
        }
        let _ = cube_syscall::close(fd as usize);
        if failed {
            crate::stdlib::free(buf);
            return -1;
        }
    }

    let out = cube_syscall::open(
        path,
        (crate::fcntl::O_WRONLY | crate::fcntl::O_TRUNC) as usize,
    );
    if out < 0 {
        check_syscall(out);
        crate::stdlib::free(buf);
        return -1;
    }
    let mut written = 0usize;
    let mut failed = false;
    while written < new_size {
        let chunk = (new_size - written).min(4096);
        let slice = core::slice::from_raw_parts(buf.add(written), chunk);
        let w = cube_syscall::write(out as usize, slice);
        if w <= 0 {
            if w < 0 {
                check_syscall(w);
            } else {
                set_errno(crate::errno::ENOSPC);
            }
            failed = true;
            break;
        }
        written += w as usize;
    }
    let close_res = cube_syscall::close(out as usize);
    crate::stdlib::free(buf);
    if failed {
        return -1;
    }
    if close_res < 0 {
        check_syscall(close_res);
        return -1;
    }
    0
}

/// Изменяет размер файла по пути
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn truncate(path: *const u8, length: i64) -> i32 {
    if path.is_null() {
        set_errno(EFAULT);
        return -1;
    }
    if length < 0 {
        set_errno(crate::errno::EINVAL);
        return -1;
    }
    let len = strlen(path);
    let slice = core::slice::from_raw_parts(path, len);
    truncate_path_impl(slice, length)
}

/// Изменяет размер открытого файла
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn ftruncate(fd: i32, length: i64) -> i32 {
    if fd < 0 {
        set_errno(crate::errno::EBADF);
        return -1;
    }
    if length < 0 {
        set_errno(crate::errno::EINVAL);
        return -1;
    }
    let mut path = [0u8; PATH_BUF_MAX];
    let plen = unsafe {
        match fd_get_path(fd, &mut path) {
            Some(n) => n,
            None => {
                set_errno(crate::errno::EBADF);
                return -1;
            }
        }
    };
    unsafe { truncate_path_impl(&path[..plen], length) }
}

/// Читает до `count` байт из файлового дескриптора `fd`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn read(fd: i32, buf: *mut u8, count: usize) -> isize {
    if fd < 0 || (buf.is_null() && count != 0) {
        set_errno(EFAULT);
        return -1;
    }

    // Сокеты живут в таблице qlibc, а не в таблице дескрипторов ядра.
    if crate::net::is_socket_fd(fd) {
        return crate::net::socket_read(fd, buf, count);
    }

    let slice = core::slice::from_raw_parts_mut(buf, count);
    check_syscall(cube_syscall::read(fd as usize, slice))
}


/// Записывает до `count` байт в файловый дескриптор `fd`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn write(fd: i32, buf: *const u8, count: usize) -> isize {
    if fd < 0 || (buf.is_null() && count != 0) {
        set_errno(EFAULT);
        return -1;
    }

    if crate::net::is_socket_fd(fd) {
        return crate::net::socket_write(fd, buf, count);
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

    if crate::net::is_socket_fd(fd) {
        let ret = crate::net::socket_close(fd);
        if ret == 0 {
            fd_clear_path(fd);
        }
        return ret;
    }

    let ret = check_syscall(cube_syscall::close(fd as usize)) as i32;
    if ret == 0 {
        fd_clear_path(fd);
    }
    ret
}


/// Перемещает смещение в открытом файле
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn lseek(fd: i32, offset: isize, whence: i32) -> isize {
    if fd < 0 || whence < 0 {
        set_errno(crate::errno::EBADF);
        return -1;
    }

    if crate::net::is_socket_fd(fd) {
        set_errno(crate::errno::ESPIPE);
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
    // Символическая ссылка может существовать только в таблице qlibc.
    if remove_symlink(slice) {
        return 0;
    }
    check_syscall(cube_syscall::unlink(slice)) as i32
}


/// Создаёт символическую ссылку `linkpath` на `target`
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn symlink(target: *const u8, linkpath: *const u8) -> i32 {
    if target.is_null() || linkpath.is_null() {
        set_errno(EFAULT);
        return -1;
    }
    let tlen = strlen(target);
    let llen = strlen(linkpath);
    if tlen == 0 {
        set_errno(crate::errno::ENOENT);
        return -1;
    }
    if tlen >= PATH_BUF_MAX || llen == 0 || llen >= PATH_BUF_MAX {
        set_errno(crate::errno::ENAMETOOLONG);
        return -1;
    }

    let link = core::slice::from_raw_parts(linkpath, llen);
    if find_symlink(link).is_some() {
        set_errno(crate::errno::EEXIST);
        return -1;
    }
    // Не перезаписываем существующий файл или директорию (в целевой системе).
    #[cfg(target_os = "none")]
    {
        let mut st = cube_syscall::KernelStat::default();
        if cube_syscall::stat(link, &mut st) >= 0 {
            set_errno(crate::errno::EEXIST);
            return -1;
        }
    }

    for i in 0..MAX_SYMLINKS {
        if !SYMLINKS[i].used {
            let e = &mut SYMLINKS[i];
            e.used = true;
            e.link_len = llen;
            e.target_len = tlen;
            e.link[..llen].copy_from_slice(link);
            e.target[..tlen].copy_from_slice(core::slice::from_raw_parts(target, tlen));
            return 0;
        }
    }
    set_errno(crate::errno::ENOSPC);
    -1
}


/// Читает цель символической ссылки без завершающего NUL
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn readlink(path: *const u8, buf: *mut u8, bufsiz: usize) -> isize {
    if path.is_null() || (buf.is_null() && bufsiz != 0) {
        set_errno(EFAULT);
        return -1;
    }
    let plen = strlen(path);
    let slice = core::slice::from_raw_parts(path, plen);
    let mut tmp = [0u8; PATH_BUF_MAX];
    let tlen = match symlink_copy_target(slice, &mut tmp) {
        Some(n) => n,
        None => {
            set_errno(crate::errno::EINVAL);
            return -1;
        }
    };
    let n = tlen.min(bufsiz);
    if n > 0 {
        core::ptr::copy_nonoverlapping(tmp.as_ptr(), buf, n);
    }
    n as isize
}


/// Меняет текущую директорию по открытому дескриптору
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn fchdir(fd: i32) -> i32 {
    if fd < 0 {
        set_errno(crate::errno::EBADF);
        return -1;
    }
    let mut path = [0u8; PATH_BUF_MAX];
    let plen = unsafe {
        match fd_get_path(fd, &mut path) {
            Some(n) => n,
            None => {
                set_errno(crate::errno::EBADF);
                return -1;
            }
        }
    };
    check_syscall(cube_syscall::chdir(&path[..plen])) as i32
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

    let ret = check_syscall(cube_syscall::dup(oldfd as usize)) as i32;
    if ret >= 0 {
        fd_copy_path(oldfd, ret);
    }
    ret
}


/// Дублирует файловый дескриптор `oldfd` в `newfd`
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn dup2(oldfd: i32, newfd: i32) -> i32 {
    if oldfd < 0 || newfd < 0 {
        set_errno(crate::errno::EBADF);
        return -1;
    }

    let ret = check_syscall(cube_syscall::dup2(oldfd as usize, newfd as usize)) as i32;
    if ret >= 0 {
        if oldfd == newfd {
            // dup2(fd, fd) не меняет дескриптор и его путь.
        } else {
            fd_copy_path(oldfd, ret);
        }
    }
    ret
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
pub unsafe extern "C" fn execv(path: *const u8, argv: *const *const u8) -> i32 {
    if path.is_null() {
        set_errno(EFAULT);
        return -1;
    }

    let mut args: [&[u8]; 32] = [b""; 32];
    args[0] = core::slice::from_raw_parts(path, strlen(path));
    let mut count = 1usize;
    if !argv.is_null() {
        let mut cur = argv;
        while count < args.len() && !(*cur).is_null() {
            let arg = *cur;
            args[count] = core::slice::from_raw_parts(arg, strlen(arg));
            count += 1;
            cur = cur.add(1);
        }
    }
    check_syscall(cube_syscall::exec(&args[..count])) as i32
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


/// Возвращает имя пользователя (в CubeOS всегда root)
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn getlogin() -> *mut u8 {
    b"root\0".as_ptr() as *mut u8
}

/// Копирует имя пользователя в буфер
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn getlogin_r(buf: *mut u8, bufsize: usize) -> i32 {
    if buf.is_null() || bufsize < 5 {
        return crate::errno::ERANGE;
    }
    crate::string::memcpy(buf, b"root\0".as_ptr(), 5);
    0
}

/// Возвращает сетевое имя узла
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn gethostname(name: *mut u8, len: usize) -> i32 {
    if name.is_null() || len == 0 {
        set_errno(EFAULT);
        return -1;
    }
    let host = &HOSTNAME.bytes[..HOSTNAME.len];
    let n = host.len().min(len - 1);
    core::ptr::copy_nonoverlapping(host.as_ptr(), name, n);
    *name.add(n) = 0;
    0
}

/// Задаёт сетевое имя узла (хранится в libc)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn sethostname(name: *const u8, len: usize) -> i32 {
    if name.is_null() {
        set_errno(EFAULT);
        return -1;
    }
    if len > HOSTNAME_MAX {
        set_errno(crate::errno::EINVAL);
        return -1;
    }
    HOSTNAME.bytes[..len].copy_from_slice(core::slice::from_raw_parts(name, len));
    HOSTNAME.len = len;
    0
}

/// Возвращает размер страницы
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn getpagesize() -> i64 {
    4096
}

/// Возвращает максимальное число открытых дескрипторов
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn getdtablesize() -> i32 {
    16
}

/// Сбрасывает изменения файла на диск (для консоли — no-op)
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn fsync(_fd: i32) -> i32 {
    0
}

/// Сбрасывает данные файла на диск
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn fdatasync(_fd: i32) -> i32 {
    0
}

/// Сбрасывает все буферы файловой системы
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn sync() {}

/// Читает с указанного смещения, не меняя текущую позицию
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pread(fd: i32, buf: *mut u8, count: usize, offset: i64) -> isize {
    let saved = crate::unistd::lseek(fd, 0, SEEK_CUR);
    if saved < 0 {
        return -1;
    }
    if crate::unistd::lseek(fd, offset as isize, SEEK_SET) < 0 {
        return -1;
    }
    let result = crate::unistd::read(fd, buf, count);
    let _ = crate::unistd::lseek(fd, saved as isize, SEEK_SET);
    result
}

/// Пишет с указанного смещения, не меняя текущую позицию
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pwrite(fd: i32, buf: *const u8, count: usize, offset: i64) -> isize {
    let saved = crate::unistd::lseek(fd, 0, SEEK_CUR);
    if saved < 0 {
        return -1;
    }
    if crate::unistd::lseek(fd, offset as isize, SEEK_SET) < 0 {
        return -1;
    }
    let result = crate::unistd::write(fd, buf, count);
    let _ = crate::unistd::lseek(fd, saved as isize, SEEK_SET);
    result
}

/// Запрашивает параметр конфигурации по имени
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pathconf(_path: *const u8, name: i32) -> i64 {
    match name {
        0 => 255,       // _PC_LINK_MAX
        1 => 255,       // _PC_MAX_CANON
        2 => 255,       // _PC_MAX_INPUT
        3 => 255,       // _PC_NAME_MAX
        4 => 256,       // _PC_PATH_MAX
        5 => 1024,      // _PC_PIPE_BUF
        6 => 1,         // _PC_CHOWN_RESTRICTED
        7 => 1,         // _PC_NO_TRUNC
        8 => 0,         // _PC_VDISABLE
        _ => { set_errno(crate::errno::EINVAL); -1 }
    }
}

/// Запрашивает параметр конфигурации по дескриптору
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn fpathconf(_fd: i32, name: i32) -> i64 {
    unsafe { pathconf(core::ptr::null(), name) }
}

/// Возвращает строку конфигурации
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn confstr(name: i32, buf: *mut u8, len: usize) -> usize {
    let value: &[u8] = match name {
        0 => b"/bin:/usr/bin", // _CS_PATH
        _ => {
            set_errno(crate::errno::EINVAL);
            return 0;
        }
    };
    let need = value.len() + 1;
    if !buf.is_null() && len > 0 {
        let n = if len > value.len() { value.len() } else { len - 1 };
        crate::string::memcpy(buf, value.as_ptr(), n);
        *buf.add(n) = 0;
    }
    need
}

/// Приостанавливает процесс; при прерывании сигналом возвращает EINTR
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn pause() -> i32 {
    set_errno(crate::errno::EINTR);
    -1
}

static mut CURRENT_BRK: usize = 0;

/// Устанавливает границу кучи процесса
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn brk(addr: *mut u8) -> i32 {
    let target = addr as usize;
    if target == 0 {
        let cur = cube_syscall::brk(0);
        unsafe { CURRENT_BRK = cur; }
        return 0;
    }
    let ret = cube_syscall::brk(target);
    if ret == target {
        unsafe { CURRENT_BRK = ret; }
        0
    } else {
        set_errno(crate::errno::ENOMEM);
        -1
    }
}

/// Увеличивает границу кучи на `increment` байт
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn sbrk(increment: isize) -> *mut u8 {
    unsafe {
        if CURRENT_BRK == 0 {
            CURRENT_BRK = cube_syscall::brk(0);
        }
        let old = CURRENT_BRK;
        if increment == 0 {
            return old as *mut u8;
        }
        let target = (old as isize + increment) as usize;
        let ret = cube_syscall::brk(target);
        if ret == target {
            CURRENT_BRK = ret;
            old as *mut u8
        } else {
            set_errno(crate::errno::ENOMEM);
            (-1isize) as *mut u8
        }
    }
}

/// Меняет местами байты в буфере
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn swab(from: *const u8, to: *mut u8, n: isize) {
    let mut i = 0;
    while i + 1 < n {
        *to.add(i as usize) = *from.add(i as usize + 1);
        *to.add(i as usize + 1) = *from.add(i as usize);
        i += 2;
    }
}

/// Устанавливает реальный и эффективный UID
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn setreuid(_ruid: u32, _euid: u32) -> i32 {
    0
}

/// Устанавливает реальный и эффективный GID
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn setregid(_rgid: u32, _egid: u32) -> i32 {
    0
}

/// Изменяет владельца открытого файла
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn fchown(_fd: i32, _owner: u32, _group: u32) -> i32 {
    0
}

/// Блокирует диапазон файла
#[cfg_attr(target_os = "none", no_mangle)]
pub extern "C" fn lockf(fd: i32, cmd: i32, _len: i64) -> i32 {
    if fd < 0 {
        set_errno(crate::errno::EBADF);
        return -1;
    }
    match cmd {
        1 | 2 | 3 => 0, // F_LOCK, F_ULOCK, F_TLOCK
        4 => 0,         // F_TEST
        _ => {
            set_errno(crate::errno::EINVAL);
            -1
        }
    }
}

#[repr(C)]
pub struct Iovec {
    pub iov_base: *mut u8,
    pub iov_len: usize,
}

/// Читает в несколько буферов
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn readv(fd: i32, iov: *const Iovec, iovcnt: i32) -> isize {
    if iov.is_null() || iovcnt <= 0 {
        set_errno(crate::errno::EINVAL);
        return -1;
    }
    let mut total = 0isize;
    for i in 0..iovcnt as usize {
        let base = (*iov.add(i)).iov_base;
        let len = (*iov.add(i)).iov_len;
        if len == 0 {
            continue;
        }
        let n = crate::unistd::read(fd, base, len);
        if n < 0 {
            return if total > 0 { total } else { -1 };
        }
        total += n;
        if (n as usize) < len {
            break;
        }
    }
    total
}

/// Пишет из нескольких буферов
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn writev(fd: i32, iov: *const Iovec, iovcnt: i32) -> isize {
    if iov.is_null() || iovcnt <= 0 {
        set_errno(crate::errno::EINVAL);
        return -1;
    }
    let mut total = 0isize;
    for i in 0..iovcnt as usize {
        let base = (*iov.add(i)).iov_base;
        let len = (*iov.add(i)).iov_len;
        if len == 0 {
            continue;
        }
        let n = crate::unistd::write(fd, base, len);
        if n < 0 {
            return if total > 0 { total } else { -1 };
        }
        total += n;
        if (n as usize) < len {
            break;
        }
    }
    total
}

/// Позиционное чтение в несколько буферов
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn preadv(fd: i32, iov: *const Iovec, iovcnt: i32, offset: i64) -> isize {
    let saved = crate::unistd::lseek(fd, 0, SEEK_CUR);
    if saved < 0 || crate::unistd::lseek(fd, offset as isize, SEEK_SET) < 0 {
        return -1;
    }
    let n = readv(fd, iov, iovcnt);
    let _ = crate::unistd::lseek(fd, saved as isize, SEEK_SET);
    n
}

/// Позиционная запись из нескольких буферов
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn pwritev(fd: i32, iov: *const Iovec, iovcnt: i32, offset: i64) -> isize {
    let saved = crate::unistd::lseek(fd, 0, SEEK_CUR);
    if saved < 0 || crate::unistd::lseek(fd, offset as isize, SEEK_SET) < 0 {
        return -1;
    }
    let n = writev(fd, iov, iovcnt);
    let _ = crate::unistd::lseek(fd, saved as isize, SEEK_SET);
    n
}
