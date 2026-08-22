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
