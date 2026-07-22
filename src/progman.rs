use core::{cell::UnsafeCell, ffi::c_void, mem::MaybeUninit};

use alloc::{
    string::{String, ToString},
    vec::Vec,
};
use allocator_api2::alloc::Allocator;
use esp_alloc::EspHeap;
use esp_radio_rtos_driver::{ThreadPtr, schedule_task_deletion, task_create};
use expel::{ElfEntry, elf_request};

struct Program<I: Allocator> {
    pid: u32,
    name: String,
    elf: expel::Elf<I>,
    task: ThreadPtr,
}

pub struct ProgramManager<'a, I: Allocator> {
    iram_allocator: I,
    programs: Vec<Program<&'a I>>,
}

impl<'a, I: Allocator> ProgramManager<'a, I> {
    pub fn new(iram_allocator: I) -> Self {
        ProgramManager {
            iram_allocator,
            programs: Vec::new(),
        }
    }

    /// Run a program
    pub fn run(&'a mut self, pbuf: &[u8]) {
        let elf =
            expel::elf_relocate(pbuf, &self.iram_allocator).expect("Lil' error in ELF stuff :(");

        let entry = elf_request(&elf, &["amogus"]).expect("No entry? :(");
        let program_name = "Shitass Program";

        let task = unsafe {
            task_create(
                program_name,
                elf_task_trampoline,
                entry as *mut c_void,
                0,
                Some(1), // Run on core 1, AKA. the second core that we use for programs
                8192,    // Per program stack size, we have 128 (arbitrary) total for all programs
            )
        };

        // Register Program
        self.programs.push(Program {
            pid: 0,
            name: program_name.to_string(),
            elf,
            task,
        });
    }

    /// Kill the running program (or programs), whatever it is lmfao
    pub fn kill(&mut self) {
        for program in &self.programs {
            unsafe {
                schedule_task_deletion(Some(program.task));
            }
        }
        self.programs.clear();
    }
}

/// Runs ELF files with a function like the one that `esp_rtos` expects
extern "C" fn elf_task_trampoline(param: *mut c_void) {
    let entry: ElfEntry = unsafe { core::mem::transmute(param) };
    entry();
}

// ---

pub struct GlobalProgramManager<'a, I: Allocator> {
    inner: UnsafeCell<MaybeUninit<ProgramManager<'a, I>>>,
}

unsafe impl<'a, I: Allocator> Sync for GlobalProgramManager<'a, I> {}

pub static PROGRAM_MANAGER: GlobalProgramManager<'static, &EspHeap> = GlobalProgramManager {
    inner: UnsafeCell::new(MaybeUninit::uninit()),
};

impl<'a, I: Allocator> GlobalProgramManager<'a, I> {
    /// Call exactly once.
    pub unsafe fn init(&self, allocator: I) {
        unsafe {
            (*self.inner.get()).write(ProgramManager::new(allocator));
        }
    }

    /// # Safety
    /// Caller must guarantee exclusive access. Must only be called after `.init()`
    pub unsafe fn get(&self) -> &mut ProgramManager<'a, I> {
        unsafe { (*self.inner.get()).assume_init_mut() }
    }
}
