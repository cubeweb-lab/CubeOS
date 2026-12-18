// тесты корутин: yield/resume, вложенный запуск и завершение
// Редактировал: CubeDev

use qlibc::coro::{Coro, CORO_FINISHED};

static mut LOG: [i32; 16] = [0; 16];
static mut LOG_POS: usize = 0;
static mut NESTED_LOG: [i32; 8] = [0; 8];
static mut NESTED_POS: usize = 0;

fn push(value: i32) {
    unsafe {
        LOG[LOG_POS] = value;
        LOG_POS += 1;
    }
}

fn push_nested(value: i32) {
    unsafe {
        NESTED_LOG[NESTED_POS] = value;
        NESTED_POS += 1;
    }
}

extern "C" fn worker(arg: *mut u8) {
    let id = arg as usize as i32;
    push(id * 10 + 1);
    qlibc::coro::yield_now();
    push(id * 10 + 2);
    qlibc::coro::yield_now();
    push(id * 10 + 3);
}

#[test]
fn test_coro_basic() {
    unsafe {
        LOG_POS = 0;
        let mut a = Coro::new(worker, 1usize as *mut u8, 16 * 1024).unwrap();
        let mut b = Coro::new(worker, 2usize as *mut u8, 16 * 1024).unwrap();

        assert_eq!(a.resume(), 0);
        assert_eq!(b.resume(), 0);
        assert_eq!(a.resume(), 0);
        assert_eq!(a.resume(), 1);
        assert!(a.is_finished());
        assert_eq!(a.status(), CORO_FINISHED);
        assert_eq!(b.resume(), 0);
        assert_eq!(b.resume(), 1);
        assert_eq!(&LOG[..LOG_POS], &[11, 21, 12, 13, 22, 23]);
    }
}

extern "C" fn nested(arg: *mut u8) {
    let child = arg as *mut Coro;
    push_nested(100);
    unsafe {
        let r = (*child).resume();
        assert_eq!(r, 1);
    }
    push_nested(102);
}

extern "C" fn inner(_arg: *mut u8) {
    push_nested(101);
}

#[test]
fn test_coro_nested() {
    unsafe {
        NESTED_POS = 0;
        let mut child = Coro::new(inner, core::ptr::null_mut(), 16 * 1024).unwrap();
        let mut parent = Coro::new(nested, &mut child as *mut Coro as *mut u8, 16 * 1024).unwrap();
        assert_eq!(parent.resume(), 1);
        assert_eq!(&NESTED_LOG[..NESTED_POS], &[100, 101, 102]);
    }
}
