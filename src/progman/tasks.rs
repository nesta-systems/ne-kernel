use crate::progman::{PROGRAM_UNREGISTRATION_BUS, global_program_manager};

#[embassy_executor::task]
pub async fn run_progman_deletions() {
    loop {
        let pid = PROGRAM_UNREGISTRATION_BUS.receive().await;
        critical_section::with(|_| unsafe {
            let pm = global_program_manager::PROGRAM_MANAGER.get();
            pm.unregister(pid);
        });
    }
}
