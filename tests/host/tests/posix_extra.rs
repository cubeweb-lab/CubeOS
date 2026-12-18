// Хост-тесты дополнительных POSIX-функций qlibc (строки, числа, время, wchar).
// Редактировал: CubeDev

use qlibc::errno::{get_errno, set_errno, EAGAIN, EBADF, EEXIST, EINVAL, ENOENT, EOVERFLOW, ERANGE};
use qlibc::locale::{localeconv, setlocale};
use qlibc::search::{insque, lfind, lsearch, remque, QElem};
use qlibc::stdlib::{strtod, strtoul};
use qlibc::string::{strerror_r, strncat, strtok_r};
use qlibc::strings::{ffs, index, rindex, strcasecmp, strncasecmp};
use qlibc::time::{gmtime_r, mktime, strftime, timegm, Tm};
use qlibc::fcntl::{lstat, posix_fallocate, Stat};
use qlibc::sched::{sched_getparam, sched_getscheduler, sched_setparam, sched_setscheduler, SchedParam};
use qlibc::semaphore::{sem_close, sem_getvalue, sem_open, sem_post, sem_trywait, sem_unlink};
use qlibc::signal::{sigtimedwait, sigwait};
use qlibc::unistd::{fchdir, ftruncate, gethostname, readlink, sethostname, symlink, truncate, unlink};
use qlibc::wchar::{mbstowcs, wcstombs};
use qlibc::wctype::{iswctype, iswalpha, towupper, wctype};

fn cstr(bytes: &[u8]) -> Vec<u8> {
    let mut v = bytes.to_vec();
    v.push(0);
    v
}

unsafe fn as_cstr(p: *const u8) -> Vec<u8> {
    let mut v = Vec::new();
    let mut i = 0;
    while *p.add(i) != 0 {
        v.push(*p.add(i));
        i += 1;
    }
    v
}

#[test]
fn test_strtok_r_and_strncat() {
    let mut text = cstr(b"alpha,beta,,gamma");
    let delim = cstr(b",");
    let mut save: *mut u8 = core::ptr::null_mut();
    let mut out: Vec<Vec<u8>> = Vec::new();
    unsafe {
        let mut tok = strtok_r(text.as_mut_ptr(), delim.as_ptr(), &mut save);
        while !tok.is_null() {
            out.push(as_cstr(tok));
            tok = strtok_r(core::ptr::null_mut(), delim.as_ptr(), &mut save);
        }
    }
    assert_eq!(out, vec![b"alpha".to_vec(), b"beta".to_vec(), b"gamma".to_vec()]);

    let mut dst = cstr(b"foo");
    let src = cstr(b"barbaz");
    unsafe {
        strncat(dst.as_mut_ptr(), src.as_ptr(), 3);
        assert_eq!(as_cstr(dst.as_ptr()), b"foobar".to_vec());
    }
}

#[test]
fn test_strerror_r() {
    let mut buf = [0u8; 64];
    let rc = unsafe { strerror_r(2, buf.as_mut_ptr(), buf.len()) };
    assert_eq!(rc, 0);
    let text = unsafe { as_cstr(buf.as_ptr()) };
    assert!(!text.is_empty());
}

#[test]
fn test_strtod_and_strtoul() {
    let s = cstr(b"  -12.5e2xyz");
    let mut end: *const u8 = core::ptr::null();
    let v = unsafe { strtod(s.as_ptr(), &mut end) };
    assert!((v + 1250.0).abs() < 1e-9);

    let s = cstr(b"0x1F");
    set_errno(0);
    let v = unsafe { strtoul(s.as_ptr(), core::ptr::null_mut(), 0) };
    assert_eq!(v, 31);
    assert_eq!(get_errno(), 0);

    let s = cstr(b"99999999999999999999999999");
    set_errno(0);
    let v = unsafe { strtoul(s.as_ptr(), core::ptr::null_mut(), 10) };
    assert_eq!(v, u64::MAX);
    assert_eq!(get_errno(), ERANGE);
}

#[test]
fn test_time_conversions() {
    let epoch: i64 = 0;
    let mut tm = Tm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 1,
        tm_mon: 0,
        tm_year: 70,
        tm_wday: 0,
        tm_yday: 0,
        tm_isdst: 0,
    };
    unsafe {
        let got = gmtime_r(&epoch, &mut tm);
        assert!(!got.is_null());
        assert_eq!((tm.tm_year, tm.tm_mon, tm.tm_mday), (70, 0, 1));

        let secs = mktime(&mut tm);
        assert_eq!(secs, 0);
        assert_eq!(timegm(&mut tm), 0);

        let fmt = cstr(b"%Y-%m-%d %H:%M:%S");
        let mut buf = [0u8; 64];
        let n = strftime(buf.as_mut_ptr(), buf.len(), fmt.as_ptr(), &tm);
        assert!(n > 0);
        assert_eq!(as_cstr(buf.as_ptr()), b"1970-01-01 00:00:00".to_vec());
    }
}

#[test]
fn test_wchar_utf8_roundtrip() {
    let src = cstr("héllo".as_bytes());
    let mut wide = [0u32; 16];
    unsafe {
        let n = mbstowcs(wide.as_mut_ptr(), src.as_ptr(), wide.len());
        assert_eq!(n, 5);
        assert_eq!(wide[0], 'h' as u32);
        assert_eq!(wide[1], 0xE9);

        let mut back = [0u8; 32];
        let m = wcstombs(back.as_mut_ptr(), wide.as_ptr(), back.len());
        assert!(m > 0);
        assert_eq!(as_cstr(back.as_ptr()), "héllo".as_bytes().to_vec());
    }
}

#[test]
fn test_locale() {
    let name = cstr(b"C");
    unsafe {
        let ret = setlocale(0, name.as_ptr());
        assert!(!ret.is_null());
        let conv = localeconv();
        assert!(!conv.is_null());
        assert_eq!(as_cstr((*conv).decimal_point), b".".to_vec());
    }
}

#[test]
fn test_wctype() {
    assert_ne!(iswalpha('A' as u32), 0);
    assert_eq!(iswalpha('1' as u32), 0);
    assert_eq!(towupper('a' as u32), 'A' as u32);
    let name = cstr(b"alpha");
    unsafe {
        let desc = wctype(name.as_ptr());
        assert_ne!(desc, 0);
        assert_ne!(iswctype('Z' as u32, desc), 0);
        assert_eq!(iswctype('7' as u32, desc), 0);
    }
}

#[test]
fn test_strings_helpers() {
    let a = cstr(b"Hello");
    let b = cstr(b"hello");
    unsafe {
        assert_eq!(strcasecmp(a.as_ptr(), b.as_ptr()), 0);
        assert_eq!(strncasecmp(a.as_ptr(), b.as_ptr(), 3), 0);
        assert_eq!(ffs(8), 4);
        assert_eq!(ffs(0), 0);
        let hay = cstr(b"abcabc");
        let needle = cstr(b"bc");
        assert_eq!(index(hay.as_ptr(), b'b' as i32), hay.as_ptr().add(1) as *mut u8);
        assert_eq!(rindex(hay.as_ptr(), b'b' as i32), hay.as_ptr().add(4) as *mut u8);
        let _ = needle;
    }
}

#[test]
fn test_search_helpers() {
    let mut arr = [0i32; 8];
    let mut nmemb = 0usize;
    unsafe {
        for v in [5i32, 7, 9] {
            lsearch(&v as *const i32 as *const u8, arr.as_mut_ptr() as *mut u8, &mut nmemb, 4, None);
        }
        assert_eq!(nmemb, 3);
        let key = 7i32;
        let found = lfind(&key as *const i32 as *const u8, arr.as_ptr() as *const u8, &mut nmemb, 4, None);
        assert!(!found.is_null());
        assert_eq!(*(found as *const i32), 7);
    }

    unsafe {
        let mut a = QElem { q_forw: core::ptr::null_mut(), q_back: core::ptr::null_mut() };
        let mut b = QElem { q_forw: core::ptr::null_mut(), q_back: core::ptr::null_mut() };
        insque(&mut b, &mut a);
        assert_eq!(a.q_forw, &mut b as *mut QElem);
        assert_eq!(b.q_back, &mut a as *mut QElem);
        remque(&mut b);
        assert!(a.q_forw.is_null());
        assert!(b.q_back.is_null());
    }
}

#[test]
fn test_named_semaphores() {
    let name = cstr(b"/qlibc_host_sem");
    unsafe {
        set_errno(0);
        let sem = sem_open(name.as_ptr(), 0o100);
        assert!(!sem.is_null());
        let mut value = 0i32;
        assert_eq!(sem_getvalue(sem, &mut value), 0);
        assert_eq!(value, 1);
        assert_eq!(sem_post(sem), 0);
        assert_eq!(sem_getvalue(sem, &mut value), 0);
        assert_eq!(value, 2);
        assert_eq!(sem_trywait(sem), 0);
        assert_eq!(sem_getvalue(sem, &mut value), 0);
        assert_eq!(value, 1);

        // Повторный эксклюзивный sem_open должен вернуть EEXIST.
        set_errno(0);
        assert!(sem_open(name.as_ptr(), 0o300).is_null());
        assert_eq!(get_errno(), EEXIST);

        assert_eq!(sem_unlink(name.as_ptr()), 0);
        assert_eq!(sem_close(sem), 0);
        set_errno(0);
        assert!(sem_open(name.as_ptr(), 0).is_null());
        assert_eq!(get_errno(), ENOENT);
    }
}

#[test]
fn test_scheduler_state() {
    unsafe {
        let mut param = SchedParam { sched_priority: 10 };
        assert_eq!(sched_setscheduler(0, 1, &param), 0);
        assert_eq!(sched_getscheduler(0), 1);
        let mut got = SchedParam { sched_priority: 0 };
        assert_eq!(sched_getparam(0, &mut got), 0);
        assert_eq!(got.sched_priority, 10);
        param.sched_priority = 20;
        assert_eq!(sched_setparam(0, &param), 0);
        assert_eq!(sched_getparam(0, &mut got), 0);
        assert_eq!(got.sched_priority, 20);

        // Возвращаем политику по умолчанию, чтобы не влиять на другие тесты.
        let reset = SchedParam { sched_priority: 0 };
        assert_eq!(sched_setscheduler(0, 0, &reset), 0);
        assert_eq!(sched_getscheduler(0), 0);
    }
}

#[test]
fn test_hostname_roundtrip() {
    let mut buf = [0u8; 64];
    unsafe {
        assert_eq!(gethostname(buf.as_mut_ptr(), buf.len()), 0);
        assert_eq!(as_cstr(buf.as_ptr()), b"cubeos".to_vec());
        let host = cstr(b"unit-host");
        assert_eq!(sethostname(host.as_ptr(), host.len() - 1), 0);
        assert_eq!(gethostname(buf.as_mut_ptr(), buf.len()), 0);
        assert_eq!(as_cstr(buf.as_ptr()), b"unit-host".to_vec());
        let reset = cstr(b"cubeos");
        assert_eq!(sethostname(reset.as_ptr(), reset.len() - 1), 0);
        set_errno(0);
        assert_eq!(sethostname(reset.as_ptr(), 65), -1);
        assert_eq!(get_errno(), EINVAL);
    }
}

#[test]
fn test_symlink_table() {
    let target = cstr(b"target/file");
    let link = cstr(b"/tmp/qlibc_host_symlink");
    unsafe {
        assert_eq!(symlink(target.as_ptr(), link.as_ptr()), 0);
        let mut st = Stat::default();
        assert_eq!(lstat(link.as_ptr(), &mut st), 0);
        assert_eq!(st.st_mode & 0o170000, 0o120000);
        assert_eq!(st.st_size, 11);

        let mut out = [0u8; 32];
        let n = readlink(link.as_ptr(), out.as_mut_ptr(), out.len());
        assert_eq!(n, 11);
        assert_eq!(&out[..11], b"target/file");

        assert_eq!(unlink(link.as_ptr()), 0);
        assert_eq!(readlink(link.as_ptr(), out.as_mut_ptr(), out.len()), -1);
        assert_eq!(get_errno(), EINVAL);
    }
}

#[test]
fn test_truncate_and_fallocate_validation() {
    let path = cstr(b"/tmp/qlibc_nonexistent");
    unsafe {
        set_errno(0);
        assert_eq!(truncate(path.as_ptr(), -1), -1);
        assert_eq!(get_errno(), EINVAL);
        set_errno(0);
        assert_eq!(ftruncate(-1, 0), -1);
        assert_eq!(get_errno(), EBADF);
        assert_eq!(fchdir(-1), -1);
        assert_eq!(get_errno(), EBADF);

        assert_eq!(posix_fallocate(-1, 0, 1), EBADF);
        assert_eq!(posix_fallocate(0, -1, 1), EINVAL);
        assert_eq!(posix_fallocate(0, 0, -1), EINVAL);
        assert_eq!(posix_fallocate(0, i64::MAX, 1), EOVERFLOW);
    }
}

#[test]
fn test_signal_wait_validation() {
    unsafe {
        let empty: u64 = 0;
        let mut got = 0i32;
        set_errno(0);
        assert_eq!(sigwait(&empty, &mut got), -1);
        assert_eq!(get_errno(), EINVAL);

        set_errno(0);
        assert_eq!(sigwait(core::ptr::null(), &mut got), -1);
        assert_eq!(get_errno(), qlibc::errno::EFAULT);

        let set: u64 = 1 << qlibc::signal::SIGUSR1;
        let timeout = qlibc::time::TimeSpec { tv_sec: 0, tv_nsec: 0 };
        set_errno(0);
        assert_eq!(sigtimedwait(&set, core::ptr::null_mut(), &timeout), -1);
        assert_eq!(get_errno(), EAGAIN);

        let bad = qlibc::time::TimeSpec { tv_sec: 0, tv_nsec: 1_000_000_000 };
        set_errno(0);
        assert_eq!(sigtimedwait(&set, core::ptr::null_mut(), &bad), -1);
        assert_eq!(get_errno(), EINVAL);
    }
}
