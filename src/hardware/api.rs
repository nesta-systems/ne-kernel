use core::mem::transmute;

use crate::hardware::peripheral_store::pin;
use alloc::slice;
use defmt::info;
use expel::{elf_register_symbol, elf_unregister_symbol};

/// Registers the Hardware API in Expel so that loaded
/// drivers can interact with Hardware directly.
pub fn register() {
    elf_register_symbol("gpio_high", (gpio_high as *const ()).addr());
    elf_register_symbol("gpio_low", (gpio_low as *const ()).addr());
    elf_register_symbol("gpio_is_high", (gpio_is_high as *const ()).addr());
}

pub fn unregister() {
    elf_unregister_symbol("gpio_high");
    elf_unregister_symbol("gpio_low");
    elf_unregister_symbol("gpio_is_high");
}

// ---

/// The C-style object that tells the Kernel what pins it requires to make
/// the device's peripherals function.
///
/// The request consists of two lists:
///
/// 1. The list of GPIO pins used for the peripherals. Every GPIO specified can be used safely with the [GPIO](types::GPIO) interface.
/// 2. The list of GPIO pins used for interruptions. The first 8 bytes correspond to the type of device and the last 8 bytes correspond to the pin.
#[repr(C)]
pub struct PeripheralRequest {
    gpios: *const u8,
    gpios_len: usize,

    interrupts: *const u16,
    interrupts_len: usize,

    create_driver_fn: usize,
}

impl PeripheralRequest {
    pub fn gpios(&self) -> &[u8] {
        unsafe { slice::from_raw_parts(self.gpios, self.gpios_len) }
    }
    pub fn interrupts(&self) -> &[u16] {
        unsafe { slice::from_raw_parts(self.interrupts, self.interrupts_len) }
    }
    pub fn get_create_driver_fn(&self) -> extern "C" fn() {
        unsafe { transmute(self.create_driver_fn as *const ()) }
    }
}

extern "C" fn gpio_high(gpio: u8) {
    info!("Setting pin {} to high", &gpio);
    unsafe { pin(gpio) }
        .expect("Couldn't set pin to High. CHANGE THIS ERROR MESSAGE LATER!!")
        .set_high();
}
extern "C" fn gpio_low(gpio: u8) {
    unsafe { pin(gpio) }
        .expect("Couldn't set pin to High. CHANGE THIS ERROR MESSAGE LATER!!")
        .set_low();
}
extern "C" fn gpio_is_high(gpio: u8) -> bool {
    unsafe { pin(gpio) }
        .expect("Couldn't set pin to High. CHANGE THIS ERROR MESSAGE LATER!!")
        .is_high()
}
