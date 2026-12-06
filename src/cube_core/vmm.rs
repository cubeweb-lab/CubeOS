#[cfg(not(feature = "nommu"))]
use crate::checks::{page_table_index, PAGE_SIZE, PTE_ADDR_MASK, PTE_PRESENT, PTE_USER, PTE_WRITABLE};
#[cfg(feature = "nommu")]
use crate::checks::{PAGE_SIZE, PTE_ADDR_MASK};
#[cfg(not(feature = "nommu"))]
use crate::memory;
use core::arch::asm;
use core::sync::atomic::{AtomicU64, Ordering};

pub const IS_NOMMU: bool = cfg!(feature = "nommu");

// PML4 slot 1 starts at 512 GiB. Slot 0 holds the kernel identity map, so user code can never alias it.
#[cfg(not(feature = "nommu"))]
pub const USER_BASE: u64 = 0x0000_0080_0000_0000;
#[cfg(not(feature = "nommu"))]
pub const USER_LIMIT: u64 = 0x0000_8000_0000_0000;

// In NOMMU mode, all tasks share the flat identity-mapped low memory region without per-process page tables.
#[cfg(feature = "nommu")]
pub const USER_BASE: u64 = 0x0000_0000_0040_0000;
#[cfg(feature = "nommu")]
pub const USER_LIMIT: u64 = 0x0000_0000_4000_0000;

#[cfg(not(feature = "nommu"))]
const ENTRIES: usize = 512;
#[cfg(not(feature = "nommu"))]
const TABLE_FLAGS: u64 = PTE_PRESENT | PTE_WRITABLE | PTE_USER;

static KERNEL_PML4: AtomicU64 = AtomicU64::new(0);

pub fn init() {
    KERNEL_PML4.store(read_cr3() & PTE_ADDR_MASK, Ordering::Relaxed);
}

pub fn kernel_cr3() -> u64 {
    KERNEL_PML4.load(Ordering::Relaxed)
}

// Skips the write when the target is already loaded: a CR3 write flashes the TLB.
#[cfg(not(feature = "nommu"))]
pub fn load_cr3(cr3: u64) {
    if read_cr3() & PTE_ADDR_MASK != cr3 {
        unsafe { asm!("mov cr3, {}", in(reg) cr3, options(nostack)) };
    }
}

#[cfg(feature = "nommu")]
pub fn load_cr3(_cr3: u64) {
    // NOMMU mode uses a single shared flat address space; CR3 is never switched.
}

pub struct AddressSpace {
    #[cfg(not(feature = "nommu"))]
    pml4: u64,
}

#[cfg(not(feature = "nommu"))]
impl AddressSpace {
    /// Creates a space whose kernel half is shared with every other space.
    pub fn new() -> Option<Self> {
        let pml4 = alloc_table()?;
        let kernel_slot0 = read_entry(kernel_cr3(), 0);
        write_entry(pml4, 0, kernel_slot0);
        Some(Self { pml4 })
    }

    pub fn activate(&self) {
        load_cr3(self.pml4);
    }

    /// Maps a fresh zeroed frame at `virt` and returns its physical address, or None on failure.
    pub fn map_user_zeroed(&mut self, virt: u64, writable: bool) -> Option<u64> {
        if !in_user_range(virt) || virt % PAGE_SIZE != 0 {
            return None;
        }
        let frame = memory::alloc_page()?;
        unsafe { core::ptr::write_bytes(frame as *mut u8, 0, PAGE_SIZE as usize) };

        if !self.map_leaf(virt, frame, writable) {
            memory::free_page(frame);
            return None;
        }
        Some(frame)
    }

    pub fn translate(&self, virt: u64) -> Option<u64> {
        let mut table = self.pml4;
        for level in (2..=4).rev() {
            let entry = read_entry(table, page_table_index(virt, level));
            if entry & PTE_PRESENT == 0 {
                return None;
            }
            table = entry & PTE_ADDR_MASK;
        }
        let leaf = read_entry(table, page_table_index(virt, 1));
        if leaf & PTE_PRESENT == 0 {
            return None;
        }
        Some((leaf & PTE_ADDR_MASK) | (virt & (PAGE_SIZE - 1)))
    }

    /// Frees every user frame and table; the caller must not be running on this space.
    pub fn destroy(self) {
        for idx in 1..ENTRIES {
            let entry = read_entry(self.pml4, idx);
            if entry & PTE_PRESENT != 0 {
                free_tree(entry & PTE_ADDR_MASK, 3);
            }
        }
        memory::free_page(self.pml4);
    }

    fn map_leaf(&mut self, virt: u64, frame: u64, writable: bool) -> bool {
        let mut table = self.pml4;
        for level in (2..=4).rev() {
            table = match next_table(table, page_table_index(virt, level)) {
                Some(next) => next,
                None => return false,
            };
        }

        let idx = page_table_index(virt, 1);
        if read_entry(table, idx) & PTE_PRESENT != 0 {
            return false;
        }
        let mut flags = PTE_PRESENT | PTE_USER;
        if writable {
            flags |= PTE_WRITABLE;
        }
        write_entry(table, idx, (frame & PTE_ADDR_MASK) | flags);
        invlpg(virt);
        true
    }
}

#[cfg(feature = "nommu")]
impl AddressSpace {
    /// Returns a handle to the shared flat identity-mapped address space.
    pub fn new() -> Option<Self> {
        Some(Self {})
    }

    pub fn activate(&self) {
        // No-op in NOMMU mode: single shared flat address space.
    }

    /// Zeroes an identity-mapped page at `virt` and returns its physical address (`virt == phys`).
    pub fn map_user_zeroed(&mut self, virt: u64, _writable: bool) -> Option<u64> {
        if !in_user_range(virt) || virt % PAGE_SIZE != 0 {
            return None;
        }
        unsafe { core::ptr::write_bytes(virt as *mut u8, 0, PAGE_SIZE as usize) };
        Some(virt)
    }

    pub fn translate(&self, virt: u64) -> Option<u64> {
        if in_user_range(virt) {
            Some(virt)
        } else {
            None
        }
    }

    pub fn destroy(self) {}
}

fn in_user_range(virt: u64) -> bool {
    (USER_BASE..USER_LIMIT).contains(&virt)
}

#[cfg(not(feature = "nommu"))]
fn next_table(table: u64, idx: usize) -> Option<u64> {
    let entry = read_entry(table, idx);
    if entry & PTE_PRESENT != 0 {
        return Some(entry & PTE_ADDR_MASK);
    }
    let child = alloc_table()?;
    write_entry(table, idx, child | TABLE_FLAGS);
    Some(child)
}

#[cfg(not(feature = "nommu"))]
fn free_tree(table: u64, level: u32) {
    for idx in 0..ENTRIES {
        let entry = read_entry(table, idx);
        if entry & PTE_PRESENT == 0 {
            continue;
        }
        let child = entry & PTE_ADDR_MASK;
        if level > 1 {
            free_tree(child, level - 1);
        } else {
            memory::free_page(child);
        }
    }
    memory::free_page(table);
}

#[cfg(not(feature = "nommu"))]
fn alloc_table() -> Option<u64> {
    let table = memory::alloc_page()?;
    unsafe { core::ptr::write_bytes(table as *mut u8, 0, PAGE_SIZE as usize) };
    Some(table)
}

// Page tables are reached through their physical address, which the kernel half identity-maps in every space.
#[cfg(not(feature = "nommu"))]
fn read_entry(table: u64, idx: usize) -> u64 {
    unsafe { *((table as *const u64).add(idx)) }
}

#[cfg(not(feature = "nommu"))]
fn write_entry(table: u64, idx: usize, value: u64) {
    unsafe { *((table as *mut u64).add(idx)) = value }
}

fn read_cr3() -> u64 {
    let value: u64;
    unsafe { asm!("mov {}, cr3", out(reg) value, options(nomem, nostack)) };
    value
}

#[cfg(not(feature = "nommu"))]
fn invlpg(virt: u64) {
    unsafe { asm!("invlpg [{}]", in(reg) virt, options(nostack)) };
};
use core::sync::atomic::{AtomicU64, Ordering};

// PML4 slot 1 starts at 512 GiB. Slot 0 holds the kernel identity map, so user code can never alias it.
pub const USER_BASE: u64 = 0x0000_0080_0000_0000;
pub const USER_LIMIT: u64 = 0x0000_8000_0000_0000;

const ENTRIES: usize = 512;
const TABLE_FLAGS: u64 = PTE_PRESENT | PTE_WRITABLE | PTE_USER;

static KERNEL_PML4: AtomicU64 = AtomicU64::new(0);

pub fn init() {
    KERNEL_PML4.store(read_cr3() & PTE_ADDR_MASK, Ordering::Relaxed);
}

pub fn kernel_cr3() -> u64 {
    KERNEL_PML4.load(Ordering::Relaxed)
}

// Skips the write when the target is already loaded: a CR3 write flushes the TLB.
pub fn load_cr3(cr3: u64) {
    if read_cr3() & PTE_ADDR_MASK != cr3 {
        unsafe { asm!("mov cr3, {}", in(reg) cr3, options(nostack)) };
    }
}

pub struct AddressSpace {
    pml4: u64,
}

impl AddressSpace {
    /// Creates a space whose kernel half is shared with every other space.
    pub fn new() -> Option<Self> {
        let pml4 = alloc_table()?;
        let kernel_slot0 = read_entry(kernel_cr3(), 0);
        write_entry(pml4, 0, kernel_slot0);
        Some(Self { pml4 })
    }

    pub fn activate(&self) {
        load_cr3(self.pml4);
    }

    /// Maps a fresh zeroed frame at `virt` and returns its physical address, or None on failure.
    pub fn map_user_zeroed(&mut self, virt: u64, writable: bool) -> Option<u64> {
        if !in_user_range(virt) || virt % PAGE_SIZE != 0 {
            return None;
        }
        let frame = memory::alloc_page()?;
        unsafe { core::ptr::write_bytes(frame as *mut u8, 0, PAGE_SIZE as usize) };

        if !self.map_leaf(virt, frame, writable) {
            memory::free_page(frame);
            return None;
        }
        Some(frame)
    }

    pub fn translate(&self, virt: u64) -> Option<u64> {
        let mut table = self.pml4;
        for level in (2..=4).rev() {
            let entry = read_entry(table, page_table_index(virt, level));
            if entry & PTE_PRESENT == 0 {
                return None;
            }
            table = entry & PTE_ADDR_MASK;
        }
        let leaf = read_entry(table, page_table_index(virt, 1));
        if leaf & PTE_PRESENT == 0 {
            return None;
        }
        Some((leaf & PTE_ADDR_MASK) | (virt & (PAGE_SIZE - 1)))
    }

    /// Frees every user frame and table; the caller must not be running on this space.
    pub fn destroy(self) {
        for idx in 1..ENTRIES {
            let entry = read_entry(self.pml4, idx);
            if entry & PTE_PRESENT != 0 {
                free_tree(entry & PTE_ADDR_MASK, 3);
            }
        }
        memory::free_page(self.pml4);
    }

    fn map_leaf(&mut self, virt: u64, frame: u64, writable: bool) -> bool {
        let mut table = self.pml4;
        for level in (2..=4).rev() {
            table = match next_table(table, page_table_index(virt, level)) {
                Some(next) => next,
                None => return false,
            };
        }

        let idx = page_table_index(virt, 1);
        if read_entry(table, idx) & PTE_PRESENT != 0 {
            return false;
        }
        let mut flags = PTE_PRESENT | PTE_USER;
        if writable {
            flags |= PTE_WRITABLE;
        }
        write_entry(table, idx, (frame & PTE_ADDR_MASK) | flags);
        invlpg(virt);
        true
    }
}

fn in_user_range(virt: u64) -> bool {
    (USER_BASE..USER_LIMIT).contains(&virt)
}

fn next_table(table: u64, idx: usize) -> Option<u64> {
    let entry = read_entry(table, idx);
    if entry & PTE_PRESENT != 0 {
        return Some(entry & PTE_ADDR_MASK);
    }
    let child = alloc_table()?;
    write_entry(table, idx, child | TABLE_FLAGS);
    Some(child)
}

fn free_tree(table: u64, level: u32) {
    for idx in 0..ENTRIES {
        let entry = read_entry(table, idx);
        if entry & PTE_PRESENT == 0 {
            continue;
        }
        let child = entry & PTE_ADDR_MASK;
        if level > 1 {
            free_tree(child, level - 1);
        } else {
            memory::free_page(child);
        }
    }
    memory::free_page(table);
}

fn alloc_table() -> Option<u64> {
    let table = memory::alloc_page()?;
    unsafe { core::ptr::write_bytes(table as *mut u8, 0, PAGE_SIZE as usize) };
    Some(table)
}

// Page tables are reached through their physical address, which the kernel half identity-maps in every space.
fn read_entry(table: u64, idx: usize) -> u64 {
    unsafe { *((table as *const u64).add(idx)) }
}

fn write_entry(table: u64, idx: usize, value: u64) {
    unsafe { *((table as *mut u64).add(idx)) = value }
}

fn read_cr3() -> u64 {
    let value: u64;
    unsafe { asm!("mov {}, cr3", out(reg) value, options(nomem, nostack)) };
    value
}

fn invlpg(virt: u64) {
    unsafe { asm!("invlpg [{}]", in(reg) virt, options(nostack)) };
}
