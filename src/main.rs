use std::ffi::c_char;

use esp_idf_svc::sys::{
    elf::{esp_elf_deinit, esp_elf_init, esp_elf_relocate, esp_elf_request, esp_elf_t},
    heap_caps_free, heap_caps_get_free_size, heap_caps_malloc, MALLOC_CAP_EXEC,
};

fn main() {
    // It is necessary to call this function once. Otherwise, some patches to the runtime
    // implemented by esp-idf-sys might not link properly. See https://github.com/esp-rs/esp-idf-template/issues/71
    esp_idf_svc::sys::link_patches();

    // Bind the log crate to the ESP Logging facilities
    esp_idf_svc::log::EspLogger::initialize_default();

    // TEST ALLOC
    unsafe {
        // Check how much executable memory is free globally
        let free_iram = heap_caps_get_free_size(MALLOC_CAP_EXEC);
        log::info!("Free IRAM (MALLOC_CAP_EXEC): {} bytes", free_iram);

        // Try to allocate exactly 8 bytes of IRAM manually
        let ptr = heap_caps_malloc(8, MALLOC_CAP_EXEC);
        if ptr.is_null() {
            log::error!("Direct heap_caps_malloc for EXEC memory failed!");
        } else {
            log::info!("Direct EXEC alloc succeeded at: {:?}", ptr);
            heap_caps_free(ptr);
        }
    }

    // Test ELF Loading functionality
    let mut elf: esp_elf_t = Default::default();

    // load
    let elf_file_data_bytes = include_bytes!("../elf/return67");

    unsafe {
        esp_elf_init(&mut elf);
        esp_elf_relocate(&mut elf, elf_file_data_bytes as *const u8);
        let return_value = esp_elf_request(&mut elf, 0, 0, 0 as *mut *mut c_char);
        esp_elf_deinit(&mut elf);

        log::info!("ELF Returned: {return_value}");
    }

    log::info!("Hello, world!");
}
