use core::ptr::slice_from_raw_parts;

use alloc::string::String;
use defmt::{error, info};
use esp_println::print;
use esp_radio_rtos_driver::usleep;
use expel::elf_register_symbol;

use crate::progman;

pub fn export_all() {
    // DEBUG
    elf_register_symbol("nek_serial_print", (nek_serial_print as *const ()).addr());

    // KERNEL SHIT
    elf_register_symbol("nek_program_run", (nek_program_run as *const ()).addr());

    // LIBC
    elf_register_symbol("exit", (exit as *const ()).addr());
    elf_register_symbol("sleep", (sleep as *const ()).addr());
}

// PROGRAM MANAGEMENT
#[unsafe(no_mangle)]
pub extern "C" fn nek_program_run(
    ptr: *const u8,
    len: usize,
    name_ptr: *const u8,
    name_len: usize,
) {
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

// LIBC
#[unsafe(no_mangle)]
pub extern "C" fn exit() {
    progman::current_task_kill();
    info!("EXIT SIGNAL SENT");
}

#[unsafe(no_mangle)]
pub extern "C" fn sleep(seconds: u32) {
    usleep(seconds * 1_000_000); // usleep is in microseconds
    // usleep(seconds * 500_000);
}
