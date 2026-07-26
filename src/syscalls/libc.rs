use defmt::info;
use esp_radio_rtos_driver::usleep;
use expel::elf_register_symbol;

use crate::progman;

pub fn export_all() {
    elf_register_symbol("exit", (exit as *const ()).addr());
    elf_register_symbol("sleep", (sleep as *const ()).addr());
}

#[unsafe(no_mangle)]
pub extern "C" fn exit() {
    progman::current_task_kill();
    info!("EXIT SIGNAL SENT");
}

#[unsafe(no_mangle)]
pub extern "C" fn sleep(seconds: u32) {
    usleep(seconds * 1_000_000); // usleep is in microseconds
}
