use defmt::error;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel};
use esp_alloc::EspHeap;
use esp_radio_rtos_driver::{current_task, schedule_task_deletion};

use crate::progman::global_program_manager::PROGRAM_MANAGER;

mod global_program_manager;
mod program_manager;
/// Tasks that run the deletion of programs
pub mod tasks;

static PROGRAM_UNREGISTRATION_BUS: Channel<CriticalSectionRawMutex, u32, 16> = Channel::new();

/// Initialize the program manager, this must only be done once
pub unsafe fn init(allocator: &'static EspHeap) {
    unsafe {
        PROGRAM_MANAGER.init(allocator);
    }
}

/// Run specified program
pub fn run(program: &[u8], name: &str) {
    PROGRAM_MANAGER.run(program, name);
}

/// Returns the PID of the currently running task
pub fn current_task_pid() -> Option<u32> {
    critical_section::with(|_| unsafe {
        let pm = PROGRAM_MANAGER.get();
        pm.program_from_task(&current_task())
            .map(|prog| prog.1.pid())
    })
}

/// Asynchronously sends a signal to safely stop and unregister the currently running task
pub async fn current_task_kill_async() {
    let optional_pid = current_task_pid();
    if let Some(pid) = optional_pid {
        PROGRAM_UNREGISTRATION_BUS.send(pid).await;
    }
    unsafe {
        schedule_task_deletion(None);
    }
}

/// Synchronously sends a signal to safely stop and unregister the currently running task
pub fn current_task_kill() {
    // First send the signal to unregister everything else (safely from core 0)
    let optional_pid = current_task_pid();
    if let Some(pid) = optional_pid {
        match PROGRAM_UNREGISTRATION_BUS.try_send(pid) {
            Ok(_) => (),
            Err(_) => {
                error!("[PROG MAN] Couldn't send signal to unregister the current task");
                panic!("[PROG MAN] Couldn't send signal to unregister the current task");
            }
        };
    }
    // Then stop program from running
    unsafe {
        schedule_task_deletion(None);
    }
}
