/// Registers the Hardware API in Expel so that loaded
/// drivers can interact with Hardware directly.
pub fn register() {
    ()
}

pub fn unregister() {
    ()
}

// ---

extern "C" fn gpio_high(gpio: u8) {
    todo!()
}
extern "C" fn gpio_low(gpio: u8) {
    todo!()
}
extern "C" fn gpio_is_high(gpio: u8) -> bool {
    todo!()
}
