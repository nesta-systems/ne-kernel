use core::{cell::UnsafeCell, mem::MaybeUninit};

use alloc::{
    string::{String, ToString},
    vec::Vec,
};
use allocator_api2::alloc::Allocator;
use esp_alloc::EspHeap;

struct Program<I: Allocator> {
    pid: u32,
    name: String,
    elf: expel::Elf<I>,
    task: (), // TODO: Add task handle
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

    /// Run a program, this function never returns and WILL crash when killed
    pub fn run(&'a mut self, pbuf: &[u8]) -> ! {
        let elf =
            expel::elf_relocate(pbuf, &self.iram_allocator).expect("Lil' error in ELF stuff :(");
        self.programs.push(Program {
            pid: 0,
            name: "Shit".to_string(),
            elf,
            task: (),
        });
        let entry = expel::elf_request(&self.programs.get(0).unwrap().elf, &["amogus"]);
        entry.unwrap()();
    }

    /// Kill the running program (or programs), whatever it is lmfao
    pub fn kill(&mut self) {
        self.programs.clear();
    }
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
