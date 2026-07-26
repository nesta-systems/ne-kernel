use core::{alloc::Layout, ptr::slice_from_raw_parts};

use alloc::string::String;
use defmt::error;
use esp_println::print;
use expel::elf_register_symbol;

use crate::progman;

pub fn export_all() {
    elf_register_symbol("nek_serial_print", (nek_serial_print as *const ()).addr());
    elf_register_symbol("nek_program_run", (nek_program_run as *const ()).addr());

    // Rust-compatible alloc functions
    elf_register_symbol("nek_alloc", (nek_alloc as *const ()).addr());
    elf_register_symbol("nek_alloc_zeroed", (nek_alloc_zeroed as *const ()).addr());
    elf_register_symbol("nek_realloc", (nek_realloc as *const ()).addr());
    elf_register_symbol("nek_dealloc", (nek_dealloc as *const ()).addr());
}

// PROGRAM MANAGEMENT
#[unsafe(no_mangle)]
extern "C" fn nek_program_run(ptr: *const u8, len: usize, name_ptr: *const u8, name_len: usize) {
    let pbuf = slice_from_raw_parts(ptr, len);

    if name_ptr.is_null() {
        error!("[nek_program_run] pointer specified is null");
        return;
    }
    let bytes = unsafe { core::slice::from_raw_parts(name_ptr, name_len) };

    unsafe {
        progman::run(&*pbuf, &String::from_utf8_lossy(bytes));
    }
}

// LOGGING
#[unsafe(no_mangle)]
extern "C" fn nek_serial_print(ptr: *const u8, len: usize) {
    if ptr.is_null() {
        error!("[nek_serial_print] pointer specified is null");
        return;
    }

    let bytes = unsafe { core::slice::from_raw_parts(ptr, len) };

    match core::str::from_utf8(bytes) {
        Ok(s) => print!("{s}"),
        Err(_) => print!("{}", String::from_utf8_lossy(bytes)),
    }
}

#[unsafe(no_mangle)]
extern "C" fn nek_alloc(layout_size: usize, layout_align: usize) -> *mut u8 {
    unsafe {
        alloc::alloc::alloc(
            Layout::from_size_align(layout_size, layout_align)
                .expect("[nek_alloc] Couldn't create layout"),
        )
    }
}

#[unsafe(no_mangle)]
extern "C" fn nek_alloc_zeroed(layout_size: usize, layout_align: usize) -> *mut u8 {
    unsafe {
        alloc::alloc::alloc_zeroed(
            Layout::from_size_align(layout_size, layout_align)
                .expect("[nek_alloc_zeroed] Couldn't create layout"),
        )
    }
}

#[unsafe(no_mangle)]
extern "C" fn nek_realloc(
    ptr: *mut u8,
    layout_size: usize,
    layout_align: usize,
    new_size: usize,
) -> *mut u8 {
    unsafe {
        alloc::alloc::realloc(
            ptr,
            Layout::from_size_align(layout_size, layout_align)
                .expect("[nek_realloc] Couldn't create layout"),
            new_size,
        )
    }
}

#[unsafe(no_mangle)]
extern "C" fn nek_dealloc(ptr: *mut u8, layout_size: usize, layout_align: usize) {
    unsafe {
        alloc::alloc::dealloc(
            ptr,
            Layout::from_size_align(layout_size, layout_align)
                .expect("[nek_dealloc] Couldn't create layout"),
        )
    }
}
