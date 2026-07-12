use alloc::string::String;
use defmt::{error, info};
use esp_println::println;
use expel::elf_register_symbol;

pub fn export_all() {
    elf_register_symbol("nek_serial_print", (nek_serial_print as *const ()).addr());
    elf_register_symbol("nek_add", (nek_add as *const ()).addr());
    info!("Address of `nek_add`: `{}`", (nek_add as *const ()).addr())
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
        Ok(s) => println!("{s}"),
        Err(_) => println!("{}", String::from_utf8_lossy(bytes)),
    }
}

// DEBUGGING
#[unsafe(no_mangle)]
extern "C" fn nek_add(a: i32, b: i32) -> i32 {
    info!("Something running?");
    a + b
}
