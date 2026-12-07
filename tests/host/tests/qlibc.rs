// Хост-тесты для базовой библиотеки qlibc (errno, ctype, string, stdlib).
// Редактировал: CubeDev

use qlibc::ctype::{isalnum, isalpha, isdigit, isspace, tolower, toupper};
use qlibc::errno::{check_syscall, get_errno, set_errno, EINVAL, ENOENT};
use qlibc::stdlib::{abs, atoi, labs, strtol};
use qlibc::string::{memcmp, memcpy, memmove, memset, strchr, strcmp, strcpy, strlen, strncmp};


#[test]
fn test_errno_and_check_syscall() {
    set_errno(0);
    assert_eq!(get_errno(), 0);

    assert_eq!(check_syscall(42), 42);
    assert_eq!(get_errno(), 0);

    assert_eq!(check_syscall(-(ENOENT as isize)), -1);
    assert_eq!(get_errno(), ENOENT);

    assert_eq!(check_syscall(-(EINVAL as isize)), -1);
    assert_eq!(get_errno(), EINVAL);
}


#[test]
fn test_ctype_functions() {
    assert_ne!(isdigit(b'7' as i32), 0);
    assert_eq!(isdigit(b'a' as i32), 0);
    assert_ne!(isalpha(b'Z' as i32), 0);
    assert_ne!(isalnum(b'9' as i32), 0);
    assert_ne!(isspace(b'\n' as i32), 0);
    assert_eq!(tolower(b'Q' as i32), b'q' as i32);
    assert_eq!(toupper(b'm' as i32), b'M' as i32);
}


#[test]
fn test_string_and_memory() {
    unsafe {
        let mut buf = [0u8; 32];
        strcpy(buf.as_mut_ptr(), b"CubeOS\0".as_ptr());
        assert_eq!(strlen(buf.as_ptr()), 6);
        assert_eq!(strcmp(buf.as_ptr(), b"CubeOS\0".as_ptr()), 0);
        assert_eq!(strncmp(buf.as_ptr(), b"Cube\0".as_ptr(), 4), 0);
        assert!(!strchr(buf.as_ptr(), b'O' as i32).is_null());
        assert!(strchr(buf.as_ptr(), b'Z' as i32).is_null());

        let mut dst = [0u8; 8];
        memcpy(dst.as_mut_ptr(), b"12345678".as_ptr(), 8);
        assert_eq!(memcmp(dst.as_ptr(), b"12345678".as_ptr(), 8), 0);

        // Проверка перекрытия в memmove
        memmove(dst.as_mut_ptr().add(2), dst.as_ptr(), 4);
        assert_eq!(&dst[..6], b"121234");

        memset(dst.as_mut_ptr(), b'X' as i32, 4);
        assert_eq!(&dst[..4], b"XXXX");
    }
}


#[test]
fn test_stdlib_conversions() {
    unsafe {
        assert_eq!(abs(-123), 123);
        assert_eq!(labs(-999_999_999_999), 999_999_999_999);
        assert_eq!(atoi(b"  -42\0".as_ptr()), -42);

        let mut end: *const u8 = core::ptr::null();
        let val = strtol(b"0x1A_rest\0".as_ptr(), &mut end, 0);
        assert_eq!(val, 26);
        assert_eq!(*end, b'_');
    }
}
