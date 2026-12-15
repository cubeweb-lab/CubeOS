// Линейный и хеш-поиск (search.h).
// Редактировал: CubeDev

use crate::stdlib::{calloc, free, malloc};
use crate::string::{memcpy, strcmp, strlen};

/// Линейный поиск с добавлением элемента при отсутствии
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn lsearch(
    key: *const u8,
    base: *mut u8,
    nmemb: *mut usize,
    size: usize,
    compar: Option<extern "C" fn(*const u8, *const u8) -> i32>,
) -> *mut u8 {
    if nmemb.is_null() || size == 0 {
        return core::ptr::null_mut();
    }
    let found = lfind(key, base, nmemb, size, compar);
    if !found.is_null() {
        return found;
    }
    let dst = base.add(*nmemb * size);
    memcpy(dst, key, size);
    *nmemb += 1;
    dst
}

/// Линейный поиск без добавления
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn lfind(
    key: *const u8,
    base: *const u8,
    nmemb: *mut usize,
    size: usize,
    compar: Option<extern "C" fn(*const u8, *const u8) -> i32>,
) -> *mut u8 {
    if nmemb.is_null() || base.is_null() || size == 0 {
        return core::ptr::null_mut();
    }
    for i in 0..*nmemb {
        let elem = base.add(i * size);
        let eq = match compar {
            Some(cmp) => cmp(key, elem) == 0,
            None => crate::string::memcmp(key, elem, size) == 0,
        };
        if eq {
            return elem as *mut u8;
        }
    }
    core::ptr::null_mut()
}

struct HEntry {
    key: *mut u8,
    data: *mut u8,
    used: bool,
}

static mut HASH_TABLE: *mut HEntry = core::ptr::null_mut();
static mut HASH_SIZE: usize = 0;
static mut HASH_USED: usize = 0;

fn hash_bytes(key: *const u8, len: usize) -> usize {
    let mut h: usize = 1469598103934665603;
    for i in 0..len {
        h ^= unsafe { *key.add(i) } as usize;
        h = h.wrapping_mul(1099511628211);
    }
    h
}

/// Создаёт хеш-таблицу на `nel` элементов
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn hcreate(nel: usize) -> i32 {
    if HASH_TABLE != core::ptr::null_mut() {
        return 0;
    }
    let size = if nel < 8 { 16 } else { nel * 2 };
    let table = calloc(size, core::mem::size_of::<HEntry>()) as *mut HEntry;
    if table.is_null() {
        return 0;
    }
    HASH_TABLE = table;
    HASH_SIZE = size;
    HASH_USED = 0;
    1
}

/// Уничтожает хеш-таблицу
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn hdestroy() {
    if HASH_TABLE != core::ptr::null_mut() {
        free(HASH_TABLE as *mut u8);
        HASH_TABLE = core::ptr::null_mut();
        HASH_SIZE = 0;
        HASH_USED = 0;
    }
}

/// Ищет или добавляет элемент в хеш-таблицу (POSIX ENTRY/ACTION API)
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn hsearch(item: Entry, action: i32) -> *mut Entry {
    if HASH_TABLE.is_null() || item.key.is_null() {
        return core::ptr::null_mut();
    }
    let key = item.key;
    let data = item.data;
    let len = strlen(key);
    let mut idx = hash_bytes(key, len) % HASH_SIZE;
    let mut first_free: *mut HEntry = core::ptr::null_mut();
    for _ in 0..HASH_SIZE {
        let entry = HASH_TABLE.add(idx);
        if !(*entry).used {
            if first_free.is_null() {
                first_free = entry;
            }
        } else if strcmp((*entry).key, key) == 0 {
            return &mut RESULT_ENTRY as *mut Entry;
        }
        idx = (idx + 1) % HASH_SIZE;
    }
    if action == 1 && !first_free.is_null() {
        (*first_free).key = key;
        (*first_free).data = data;
        (*first_free).used = true;
        HASH_USED += 1;
        RESULT_ENTRY.key = key;
        RESULT_ENTRY.data = data;
        return &mut RESULT_ENTRY as *mut Entry;
    }
    core::ptr::null_mut()
}

static mut RESULT_ENTRY: Entry = Entry {
    key: core::ptr::null_mut(),
    data: core::ptr::null_mut(),
};

#[repr(C)]
pub struct QElem {
    pub q_forw: *mut QElem,
    pub q_back: *mut QElem,
}

/// Вставляет элемент в двусвязную очередь
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn insque(elem: *mut QElem, prev: *mut QElem) {
    if elem.is_null() {
        return;
    }
    if prev.is_null() {
        (*elem).q_forw = core::ptr::null_mut();
        (*elem).q_back = core::ptr::null_mut();
        return;
    }
    (*elem).q_back = prev;
    (*elem).q_forw = (*prev).q_forw;
    if !(*prev).q_forw.is_null() {
        (*(*prev).q_forw).q_back = elem;
    }
    (*prev).q_forw = elem;
}

/// Удаляет элемент из двусвязной очереди
#[cfg_attr(target_os = "none", no_mangle)]
pub unsafe extern "C" fn remque(elem: *mut QElem) {
    if elem.is_null() {
        return;
    }
    if !(*elem).q_back.is_null() {
        (*(*elem).q_back).q_forw = (*elem).q_forw;
    }
    if !(*elem).q_forw.is_null() {
        (*(*elem).q_forw).q_back = (*elem).q_back;
    }
    (*elem).q_forw = core::ptr::null_mut();
    (*elem).q_back = core::ptr::null_mut();
}

// ENTRY-совместимый тип для hsearch
#[repr(C)]
pub struct Entry {
    pub key: *mut u8,
    pub data: *mut u8,
}

// Неиспользуемые импорты-заглушки, чтобы модуль оставался самодостаточным.
#[allow(dead_code)]
fn _unused(_: *mut u8) {
    let _ = malloc;
}
