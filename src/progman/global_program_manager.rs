use core::{cell::UnsafeCell, mem::MaybeUninit};

use allocator_api2::alloc::Allocator;
use esp_alloc::EspHeap;

use crate::progman::program_manager::ProgramManager;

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

    /// Registers and runs a program
    pub fn run(&self, program: &[u8], name: &str) {
        critical_section::with(|_| unsafe {
            let pm = PROGRAM_MANAGER.get();
            pm.run(program, name);
        });
    }

    /// # Safety
    /// Caller must guarantee exclusive access. Must only be called after `.init()`
    pub unsafe fn get(&self) -> &mut ProgramManager<'a, I> {
        unsafe { (*self.inner.get()).assume_init_mut() }
    }
}
