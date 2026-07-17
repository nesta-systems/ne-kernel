use core::ptr::slice_from_raw_parts;

use alloc::string::String;
use defmt::{error, warn};
use esp_println::print;
use expel::elf_register_symbol;

use crate::progman::PROGRAM_MANAGER;

pub fn export_all() {
    elf_register_symbol("nek_serial_print", (nek_serial_print as *const ()).addr());
    elf_register_symbol("nek_add", (nek_add as *const ()).addr());

    elf_register_symbol("nek_program_run", (nek_program_run as *const ()).addr());
    elf_register_symbol("nek_program_kill", (nek_program_kill as *const ()).addr());

    // LIBC
    elf_register_symbol("exit", (nek_program_kill as *const ()).addr());
}

// PROGRAM MANAGEMENT
#[unsafe(no_mangle)]
pub extern "C" fn nek_program_run(ptr: *const u8, len: usize) {
    let pbuf = slice_from_raw_parts(ptr, len);
    // critical_section::with(|_|
    unsafe {
        let pm = PROGRAM_MANAGER.get();
        pm.run(&*pbuf);
    }
    //);
}
#[unsafe(no_mangle)]
pub extern "C" fn nek_program_kill(_pid: u32) {
    warn!("EXPLOSION IMMINENT!!!");
    panic!("FUCKKKKK");
    // critical_section::with(|_|
    unsafe {
        let pm = PROGRAM_MANAGER.get();
        pm.kill();
    }
    // );
}

// LOGGING SYMBOLS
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

// DEBUGGING
#[unsafe(no_mangle)]
extern "C" fn nek_add(a: i32, b: i32) -> i32 {
    a + b
}
