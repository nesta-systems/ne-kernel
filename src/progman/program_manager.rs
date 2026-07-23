use core::ffi::c_void;

use alloc::{
    string::{String, ToString},
    vec::Vec,
};
use allocator_api2::alloc::Allocator;
use defmt::{error, info};
use esp_radio_rtos_driver::{ThreadPtr, task_create};
use expel::{ElfEntry, elf_request};

/// A running process currently loaded
pub struct Program<I: Allocator> {
    pid: u32,
    name: String,
    elf: expel::Elf<I>,
    task: ThreadPtr,
}

impl<I: Allocator> Program<I> {
    /// Returns the ID of this running process
    pub fn pid(&self) -> u32 {
        self.pid
    }
}

pub struct ProgramManager<'a, I: Allocator> {
    iram_allocator: I,
    next_pid: u32, // increments every time a program is loaded
    programs: Vec<Program<&'a I>>,
}

impl<'a, I: Allocator> ProgramManager<'a, I> {
    pub fn new(iram_allocator: I) -> Self {
        ProgramManager {
            iram_allocator,
            next_pid: 0,
            programs: Vec::new(),
        }
    }

    /// Run a program
    pub fn run(&'a mut self, pbuf: &[u8], name: &str) {
        let elf =
            expel::elf_relocate(pbuf, &self.iram_allocator).expect("Lil' error in ELF stuff :(");

        let entry = elf_request(&elf, &["amogus"]).expect("No entry? :(");

        let task = unsafe {
            task_create(
                name,
                elf_task_trampoline,
                entry as *mut c_void,
                0,
                Some(1), // Run on core 1, AKA. the second core that we use for programs
                8192,    // Per program stack size, we have 128 (arbitrary) total for all programs
            )
        };

        // Register Program
        self.programs.push(Program {
            pid: self.next_pid,
            name: name.to_string(),
            elf,
            task,
        });
        self.next_pid += 1;
    }

    /// Unregister the program with the specified Process ID
    pub fn unregister(&mut self, pid: u32) {
        let opt_program = self
            .programs
            .iter()
            .enumerate()
            .find(|(_, prog)| prog.pid == pid);

        match opt_program {
            Some(program) => {
                self.programs.swap_remove(program.0);
                info!("Unregistered program with PID {}", pid);
            }
            None => {
                error!("Couldn't find a process with that PID. Can't unregister");
            }
        }
    }

    // Returns the index and value of the program in the array found by the task handle
    pub fn program_from_task(&self, task: &ThreadPtr) -> Option<(usize, &Program<&I>)> {
        self.programs
            .iter()
            .enumerate()
            .find(|(_, prog)| prog.task == *task)
    }
}

/// Runs ELF files with a function like the one that `esp_rtos` expects
extern "C" fn elf_task_trampoline(param: *mut c_void) {
    let entry: ElfEntry = unsafe { core::mem::transmute(param) };
    entry();
}
